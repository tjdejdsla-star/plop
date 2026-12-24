//! 화면을 열기 앞의 문: 규약 판 맞추기와 이름·암호 확인(로그인 방식 30).
//!
//! 이미 나가 있는 아이폰 앱이 macOS 의 화면 공유에 하던 그대로 말한다. 암호는 이 PC 의 계정 암호가 아니라
//! plop 이 화면 보기에만 쓰려고 만든 것이라, 새어도 화면 말고는 열리는 것이 없고 언제든 바꿀 수 있다.
use super::pipe::End;
use super::prime;
use aws_lc_rs::cipher::{DecryptingKey, DecryptionContext, UnboundCipherKey, AES_128};
use md5::{Digest, Md5};
use std::io::{ErrorKind, Result};
use std::time::Duration;

const HELLO: &[u8; 12] = b"RFB 003.008\n";
/// 이름과 암호를 디피-헬먼으로 잠가 보내는 방식. 이것만 받는다. 암호 없는 방식은 내놓지 않는다
const NAMED: u8 = 30;
const LETTER: usize = 128;
/// 기계끼리 하는 말은 금방 온다
pub const SOON: Duration = Duration::from_secs(20);
/// 앱은 암호를 받아 두고 잇지만, 브라우저는 이어 놓고 사람에게 암호를 묻는다
const WRITTEN: Duration = Duration::from_secs(180);

/// 문 앞에서 물어볼 것.
pub trait Keeper {
    /// 거듭 틀려 잠가 둔 때인가
    fn shut(&self) -> bool;
    fn right(&self, password: &str) -> bool;
}

/// 맞으면 지나가고, 틀리면 까닭을 말하고 끝낸다. 폰은 까닭의 "too many" 를 보고 잠긴 것을 안다.
pub fn pass(line: &End, keeper: &impl Keeper) -> Result<()> {
    line.put(HELLO)?;
    let mut theirs = [0; HELLO.len()];
    line.fill(&mut theirs, SOON)?;
    if &theirs != HELLO {
        return Err(ErrorKind::InvalidData.into());
    }
    if keeper.shut() {
        return refuse(line, &[0], "too many authentication failures");
    }
    line.put(&[1, NAMED])?;
    let mut chosen = [0];
    line.fill(&mut chosen, SOON)?;
    if chosen != [NAMED] {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut mine = [0; 32];
    getrandom::fill(&mut mine).map_err(|_| ErrorKind::Other)?;
    line.put(&[&[0, prime::GENERATOR][..], &(prime::SIZE as u16).to_be_bytes(), &prime::prime(), &prime::power(&[prime::GENERATOR], &mine)].concat())?;
    let (mut letter, mut theirs) = ([0; LETTER], [0; prime::SIZE]);
    line.fill(&mut letter, WRITTEN)?;
    line.fill(&mut theirs, SOON)?;
    let password = unlock(&prime::power(&theirs, &mine), letter).ok_or(ErrorKind::InvalidData)?;
    match keeper.right(&password) {
        true => line.put(&0u32.to_be_bytes()),
        false => refuse(line, &1u32.to_be_bytes(), "wrong name or password"),
    }
}

fn refuse(line: &End, sign: &[u8], why: &str) -> Result<()> {
    line.put(&[sign, &(why.len() as u32).to_be_bytes(), why.as_bytes()].concat())?;
    Err(ErrorKind::PermissionDenied.into())
}

/// 앞 64바이트는 이름, 뒤 64바이트는 암호. 이름은 폰이 화면에 보이려고 쓰는 것이라 가리지 않는다.
fn unlock(shared: &[u8], mut letter: [u8; LETTER]) -> Option<String> {
    let key = UnboundCipherKey::new(&AES_128, &Md5::digest(shared)).ok()?;
    let plain = DecryptingKey::ecb(key).ok()?.decrypt(&mut letter, DecryptionContext::None).ok()?;
    let word = plain.get(LETTER / 2..)?.split(|b| *b == 0).next()?;
    String::from_utf8(word.to_vec()).ok()
}
