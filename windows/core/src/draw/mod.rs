//! 조립법(JSON) 하나로 흰 도자기 모형 그림을 그린다. AI 는 무엇을 어디에 둘지만 적고 재질, 빛, 카메라, 그림자는 여기서 정하므로 어느 AI 가 적어도 그림체가 같다.
//! 코드가 아니라 자료만 받으므로 조립법이 이 컴퓨터에서 할 수 있는 일은 그림뿐이다.
//!
//!   recipe  조립법 읽기(shape: 부품의 모양)
//!   trace   빛을 따라가며 그리기(stage: 물건과 창빛, dice: 고르게 흩뿌린 수, finish: 알갱이를 걷고 그림자를 얹기)
mod dice;
mod finish;
mod recipe;
mod shape;
mod stage;
mod trace;
pub use recipe::{read, Scene};
pub use trace::{render, Light};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cup() -> serde_json::Value {
        json!({"face": 20, "above": 24, "parts": [
            {"shape": "turned", "points": [[0, 0], [0.5, 0.1], [0.6, 1.0]], "wall": 0.08},
            {"shape": "cylinder", "r": 1, "h": 0.1, "at": [0, 0, 0.05], "color": "ink"},
            {"shape": "모르는 것"}
        ]})
    }

    #[test]
    fn a_picture_has_the_thing_in_the_middle_and_empty_corners() {
        let scene = read(&cup()).unwrap();
        assert_eq!(scene.parts.len(), 2, "모르는 부품은 뺀다");
        let clear = |p: &trace::Picture, x: usize, y: usize| p.rgba[(y * p.size + x) * 4 + 3];
        let (day, night) = (render(&scene, Light::Day, 40, 4, 2), render(&scene, Light::Night, 40, 4, 2));
        for p in [&day, &night] {
            assert_eq!((p.size, clear(p, 0, 0), clear(p, 39, 39)), (40, 0, 0));
            assert!(clear(p, 20, 20) > 200);
        }
        assert_ne!(day.rgba, night.rgba);
        assert_eq!(day.rgba, render(&scene, Light::Day, 40, 4, 1).rgba, "몇 손이 그려도 같다");
    }

    #[test]
    fn a_broken_recipe_is_refused_with_a_reason() {
        for bad in [json!({}), json!({"parts": []}), json!({"parts": [{"shape": "box", "size": [0, 0, 0]}, {"shape": "tube"}]}), json!([1])] {
            assert!(read(&bad).is_err(), "{bad}");
        }
        let wild = json!({"face": "x", "above": 900, "parts": vec![json!({"shape": "ball", "r": 1e30, "at": [1e30, 0, 0], "repeat": {"n": 1e9, "step": [1, 0, 0]}}); 400]});
        assert!(read(&wild).map_or(true, |s| s.parts.len() <= 220), "넘치는 값은 줄인다");
    }
}
