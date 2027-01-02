//! 도구 부르기 하나를 문에 물어, 일의 단계에 맞는 답을 준다.
use super::super::levels::Level;
use super::super::Call;
use super::{scripted, tool_of, Gate, No};
use crate::app::A;
use crate::chrome::Doors;
use crate::lastask;

/// plop 밖의 세션이 Chrome 에서 하는 일 가운데 그 창에서 사람이 볼 것인가. 보기와 옮겨 가기만 아니다.
pub fn outside(app: &A, call: &Call<'_>) -> bool {
    let gate = app.of::<Gate>();
    gate.knows(Doors::now(app));
    scripted(call.tool) || gate.alone(call.tool, call.input).is_some()
}

/// 막거나(by_hand 가 비었으면) 사람에게 물어야 하면 그 까닭. plop 의 화면은 어느 단계에서도 누르지 않는다.
/// 맡긴 Super 일은 묻지 않고 사용자 몫으로 남기고, Auto 와 Super 대화는 대상을 알 때만 그 자리에서 묻는다. 그 아래는 누를 때마다 이미 사람이 본다.
pub fn door(app: &A, call: &Call<'_>, level: Level) -> Option<No> {
    let job = call.job.filter(|_| scripted(call.tool) || tool_of(call.tool).is_some())?;
    let gate = app.of::<Gate>();
    gate.knows(Doors::now(app));
    let no = gate.stop(job, call.tool, call.input, call.id)?;
    let left = app.store.job(job).is_some_and(|j| lastask::fits(level, &j));
    let no = if left { no } else { no.alone(call.tool) };
    let asks = if level >= Level::Auto { !left && !no.by_hand.is_empty() } else { !no.never() };
    if asks {
        gate.asked(job, call.input);
    }
    (level >= Level::Auto || no.never()).then_some(no)
}
