//! 큰 홀수를 법으로 하는 거듭제곱(몽고메리). 폰이 이름과 암호를 잠그는 열쇠를 둘이 나눠 만드는 데만 쓴다.
//! 이미 있는 암호 상자(aws-lc-rs)는 이 옛 방식을 내주지 않는다.

/// RFC 3526 의 2048비트 소수
const PRIME: &str = "ffffffffffffffffc90fdaa22168c234c4c6628b80dc1cd129024e088a67cc74020bbea63b139b22514a08798e3404dd\
ef9519b3cd3a431b302b0a6df25f14374fe1356d6d51c245e485b576625e7ec6f44c42e9a637ed6b0bff5cb6f406b7edee386bfb5a899fa5\
ae9f24117c4b1fe649286651ece45b3dc2007cb8a163bf0598da48361c55d39a69163fa8fd24cf5f83655d23dca3ad961c62f356208552bb\
9ed529077096966d670c354e4abc9804f1746c08ca18217c32905e462e36ce3be39e772c180e86039b2783a2ec07a28fb5c55df06f4c52c9\
de2bcbf6955817183995497cea956ae515d2261898fa051015728e5a8aacaa68ffffffffffffffff";
pub const SIZE: usize = 256;
pub const GENERATOR: u8 = 2;
const LIMBS: usize = SIZE / 8;

type Big = [u64; LIMBS];

pub fn prime() -> [u8; SIZE] {
    let digit = |b: u8| (b as char).to_digit(16).unwrap_or(0) as u8;
    let hex = PRIME.as_bytes();
    std::array::from_fn(|i| digit(hex[i * 2]) << 4 | digit(hex[i * 2 + 1]))
}

fn big(bytes: &[u8]) -> Big {
    let mut out = [0; LIMBS];
    for (at, b) in bytes.iter().rev().enumerate().take(SIZE) {
        out[at / 8] |= u64::from(*b) << (at % 8 * 8);
    }
    out
}

fn under(a: &Big, b: &Big) -> bool {
    a.iter().rev().lt(b.iter().rev())
}

fn minus(a: &mut Big, b: &Big) {
    let mut borrow = false;
    for (x, y) in a.iter_mut().zip(b) {
        let (d, first) = x.overflowing_sub(*y);
        let (d, second) = d.overflowing_sub(borrow.into());
        (*x, borrow) = (d, first || second);
    }
}

/// a·b/R. 한 칸씩 곱하며 낮은 칸을 0 으로 만들어 버린다. 법의 가장 낮은 칸이 -1 이라 그 역수는 1 이다.
fn times(a: &Big, b: &Big, p: &Big) -> Big {
    let mut sum = [0u64; LIMBS + 2];
    let add = |sum: &mut [u64; LIMBS + 2], x: &Big, by: u64| {
        let mut carry = 0u128;
        for (s, x) in sum.iter_mut().zip(x) {
            carry += u128::from(*s) + u128::from(*x) * u128::from(by);
            *s = carry as u64;
            carry >>= 64;
        }
        carry += u128::from(sum[LIMBS]);
        sum[LIMBS] = carry as u64;
        sum[LIMBS + 1] += (carry >> 64) as u64;
    };
    for limb in b {
        add(&mut sum, a, *limb);
        let low = sum[0];
        add(&mut sum, p, low);
        sum.copy_within(1.., 0);
        sum[LIMBS + 1] = 0;
    }
    let mut out: Big = std::array::from_fn(|i| sum[i]);
    if sum[LIMBS] != 0 || !under(&out, p) {
        minus(&mut out, p);
    }
    out
}

/// base^exponent. 둘 다 큰 자리부터.
pub fn power(base: &[u8], exponent: &[u8]) -> [u8; SIZE] {
    let p = big(&prime());
    let mut one = [0; LIMBS];
    one[0] = 1;
    // R² = 2^(2·2048): 1 을 두 배씩 불린다
    let mut lift = one;
    for _ in 0..2 * SIZE * 8 {
        let over = lift[LIMBS - 1] >> 63 == 1;
        let mut carry = 0;
        for x in &mut lift {
            (*x, carry) = (*x << 1 | carry, *x >> 63);
        }
        if over || !under(&lift, &p) {
            minus(&mut lift, &p);
        }
    }
    let step = times(&big(base), &lift, &p);
    let mut out = times(&one, &lift, &p);
    for bit in exponent.iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1)) {
        out = times(&out, &out, &p);
        if bit == 1 {
            out = times(&out, &step, &p);
        }
    }
    let out = times(&out, &one, &p);
    std::array::from_fn(|i| (out[(SIZE - 1 - i) / 8] >> ((SIZE - 1 - i) % 8 * 8)) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_powers_are_right_and_both_sides_meet() {
        let mut want = [0; SIZE];
        want[SIZE - 2..].copy_from_slice(&3125u16.to_be_bytes());
        assert_eq!(power(&[5], &[5]), want);
        let mut last = prime();
        last[SIZE - 1] -= 1;
        assert_eq!(power(&last, &[2])[SIZE - 1], 1, "(p-1)² 은 1");
        assert_eq!(power(&[7], &last)[SIZE - 1], 1, "페르마: 7^(p-1) 은 1");
        let (a, b) = ([0x9d; 32], [0x5e; SIZE]);
        assert_eq!(power(&power(&[GENERATOR], &a), &b), power(&power(&[GENERATOR], &b), &a));
    }
}
