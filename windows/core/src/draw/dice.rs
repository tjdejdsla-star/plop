//! 고르게 흩뿌린 수(Kensler, Correlated Multi-Jittered Sampling). 그림이 늘 같게 나오도록 자리에서 셈한다.

#[derive(Clone, Copy)]
pub struct Dice {
    /// 몇 번째 빛살인가
    pub s: u32,
    /// 한 변의 빛살 수
    pub m: u32,
    pub seed: u32,
    pub dim: u32,
}
fn shuffle(mut i: u32, l: u32, p: u32) -> u32 {
    let mut w = l - 1;
    for k in [1, 2, 4, 8, 16] {
        w |= w >> k
    }
    loop {
        i ^= p;
        i = i.wrapping_mul(0xe170893d);
        i ^= p >> 16;
        i ^= (i & w) >> 4;
        i ^= p >> 8;
        i = i.wrapping_mul(0x0929eb3f);
        i ^= p >> 23;
        i ^= (i & w) >> 1;
        i = i.wrapping_mul(1 | p >> 27);
        i = i.wrapping_mul(0x6935fa69);
        i ^= (i & w) >> 11;
        i = i.wrapping_mul(0x74dcb303);
        i ^= (i & w) >> 2;
        i = i.wrapping_mul(0x9e501cc3);
        i ^= (i & w) >> 2;
        i = i.wrapping_mul(0xc860a3df);
        i &= w;
        i ^= i >> 5;
        if i < l {
            return i.wrapping_add(p) % l;
        }
    }
}
fn noise(mut i: u32, p: u32) -> f32 {
    i ^= p;
    i ^= i >> 17;
    i ^= i >> 10;
    i = i.wrapping_mul(0xb36534e5);
    i ^= i >> 12;
    i ^= i >> 21;
    i = i.wrapping_mul(0x93fc4795);
    i ^= 0xdf6e307f;
    i ^= i >> 17;
    i = i.wrapping_mul(1 | p >> 18);
    i as f32 / 4_294_967_808.0
}
impl Dice {
    pub fn two(&mut self) -> (f32, f32) {
        self.dim += 1;
        let p = self.seed.wrapping_add(self.dim.wrapping_mul(0x9E37_79B9)) ^ self.dim.wrapping_mul(0x85EB_CA6B);
        let s = shuffle(self.s, self.m * self.m, p.wrapping_mul(0x5163_3e2d));
        let (sx, sy) = (shuffle(s % self.m, self.m, p.wrapping_mul(0x68bc_21eb)), shuffle(s / self.m, self.m, p.wrapping_mul(0x02e5_be93)));
        let (jx, jy) = (noise(s, p.wrapping_mul(0x967a_889b)), noise(s, p.wrapping_mul(0x368c_c8b7)));
        (((s % self.m) as f32 + (sy as f32 + jx) / self.m as f32) / self.m as f32, ((s / self.m) as f32 + (sx as f32 + jy) / self.m as f32) / self.m as f32)
    }
}
