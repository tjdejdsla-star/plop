//! 터미널에서 쓰는 plop. 설치하면 <설치 폴더>\bin\plop.exe 가 된다. 창이 있는 plop.exe 는 터미널에 글을 찍지 못해 따로 둔다.
fn main() {
    std::process::exit(plop_core::command::client::main());
}
