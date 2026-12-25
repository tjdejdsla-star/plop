//! 두 쪽을 견주는 셈. 적은 것이 우연일 확률로 나아졌는지 나빠졌는지 정한다.
use super::Goal;
use std::collections::HashMap;

/// 나아졌다고 볼 만큼 우연 같지 않다 / 나빠졌다고 볼 만큼
const GOOD: f64 = 0.03;
const BAD: f64 = 0.1;

/// 한쪽 일들의 값(goal 마다). 모르는 값은 빠져 있다.
pub type Side = HashMap<Goal, Vec<f64>>;

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Better,
    Worse(&'static str),
    Unsure,
}

fn ln_choose(n: usize, k: usize) -> f64 {
    let ln = |m: usize| (2..=m).map(|x| (x as f64).ln()).sum::<f64>();
    ln(n) - ln(k) - ln(n - k)
}

/// n 가운데 a 가 m 가운데 b 보다 이만큼 적을 우연의 확률(한쪽, 피셔).
pub fn fisher(a: usize, n: usize, b: usize, m: usize) -> f64 {
    if n == 0 || m == 0 {
        return 1.0;
    }
    let (hits, all) = (a + b, ln_choose(n + m, n));
    let fits = |i: &usize| *i <= hits && *i <= n && n - i <= n + m - hits;
    (0..=a).filter(fits).map(|i| (ln_choose(hits, i) + ln_choose(n + m - hits, n - i) - all).exp()).sum()
}

/// 1 - erf(x). 소수 일곱째 자리까지 맞는 어림(Abramowitz-Stegun 7.1.26).
fn erfc(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let p = [0.254829592, -0.284496736, 1.421413741, -1.453152027, 1.061405429].iter().rev().fold(0.0, |sum, a| (sum + a) * t);
    let y = p * (-x * x).exp();
    if x < 0.0 {
        2.0 - y
    } else {
        y
    }
}

/// x 가 y 보다 이만큼 작을 우연의 확률(한쪽, 순위 합, 같은 값 보정).
pub fn ranksum(x: &[f64], y: &[f64]) -> f64 {
    let (n, m) = (x.len() as f64, y.len() as f64);
    if n < 5.0 || m < 5.0 {
        return 1.0;
    }
    let mut both: Vec<(f64, bool)> = x.iter().map(|v| (*v, true)).chain(y.iter().map(|v| (*v, false))).collect();
    both.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut rank, mut ties, mut before) = (0.0, 0.0, 0.0);
    for same in both.chunk_by(|a, b| a.0 == b.0) {
        let t = same.len() as f64;
        ties += t.powi(3) - t;
        rank += same.iter().filter(|v| v.1).count() as f64 * (before + (t + 1.0) / 2.0);
        before += t;
    }
    let all = n + m;
    let var = n * m / 12.0 * (all + 1.0 - ties / (all * (all - 1.0)));
    if var <= 0.0 {
        return 1.0;
    }
    let z = (rank - n * (n + 1.0) / 2.0 - n * m / 2.0 + 0.5) / var.sqrt();
    0.5 * erfc(-z / std::f64::consts::SQRT_2)
}

/// x 쪽이 y 쪽보다 적은 것이 우연일 확률.
fn less(goal: Goal, x: &[f64], y: &[f64]) -> f64 {
    let hits = |v: &[f64]| v.iter().filter(|v| **v > 0.0).count();
    if goal.is_share() {
        fisher(hits(x), x.len(), hits(y), y.len())
    } else {
        ranksum(x, y)
    }
}

/// 대표하는 값: 쓴 양은 가운데 값, 나머지는 평균.
pub fn mid(goal: Goal, v: &[f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    if goal != Goal::Use {
        return Some(v.iter().sum::<f64>() / v.len() as f64);
    }
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    Some((v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0)
}

/// 바꾼 쪽(new)과 원래(old)를 견준다. 다시 하는 일이 늘면 목표가 나아졌어도 나쁘다.
pub fn judge(goal: Goal, new: &Side, old: &Side) -> Verdict {
    let (a, b) = (&new[&goal], &old[&goal]);
    if less(goal, b, a) < BAD && mid(goal, a) > mid(goal, b) {
        return Verdict::Worse("오히려 나빠져서");
    }
    if less(Goal::Redo, &old[&Goal::Redo], &new[&Goal::Redo]) < BAD {
        return Verdict::Worse("다시 하는 일이 늘어서");
    }
    // 좋아졌지만 쓴 양이 크게 늘었으면 더 본다
    let dear = goal != Goal::Use && matches!((mid(Goal::Use, &new[&Goal::Use]), mid(Goal::Use, &old[&Goal::Use])), (Some(a), Some(b)) if a > b * 1.5);
    if less(goal, a, b) < GOOD && !dear {
        return Verdict::Better;
    }
    Verdict::Unsure
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(goal: Goal, v: &[f64], redo: &[f64]) -> Side {
        let mut s: Side = Goal::ALL.into_iter().map(|g| (g, vec![])).collect();
        s.insert(Goal::Redo, redo.to_vec());
        s.insert(goal, v.to_vec());
        s
    }

    #[test]
    fn chances_match_known_values() {
        assert!((fisher(1, 10, 9, 10) - 0.00054667).abs() < 1e-6, "{}", fisher(1, 10, 9, 10));
        assert_eq!((fisher(0, 0, 3, 5), fisher(5, 5, 5, 5)), (1.0, 1.0));
        assert!((erfc(0.5) - 0.4795001).abs() < 1e-6 && (erfc(-0.5) - 1.5204999).abs() < 1e-6);
        let (low, high) = ([1.0, 2.0, 3.0, 4.0, 5.0, 6.0], [7.0, 8.0, 9.0, 10.0, 11.0, 12.0]);
        assert!(ranksum(&low, &high) < 0.005 && ranksum(&high, &low) > 0.99);
        assert_eq!((ranksum(&low[..4], &high), ranksum(&[0.0; 6], &[0.0; 6])), (1.0, 1.0));
    }

    #[test]
    fn only_a_clear_gain_without_more_redone_work_counts() {
        let (few, many, none) = ([0.0; 12], [2.0; 12], [0.0; 12]);
        assert_eq!(judge(Goal::Fail, &side(Goal::Fail, &few, &none), &side(Goal::Fail, &many, &none)), Verdict::Better);
        assert_eq!(judge(Goal::Fail, &side(Goal::Fail, &many, &none), &side(Goal::Fail, &few, &none)), Verdict::Worse("오히려 나빠져서"));
        assert_eq!(judge(Goal::Fail, &side(Goal::Fail, &few, &[1.0; 12]), &side(Goal::Fail, &many, &none)), Verdict::Worse("다시 하는 일이 늘어서"));
        assert_eq!(judge(Goal::Fail, &side(Goal::Fail, &few, &none), &side(Goal::Fail, &few, &none)), Verdict::Unsure);
        let (mut dear, mut cheap) = (side(Goal::Fail, &few, &none), side(Goal::Fail, &many, &none));
        dear.insert(Goal::Use, vec![3.0; 12]);
        cheap.insert(Goal::Use, vec![1.0; 12]);
        assert_eq!(judge(Goal::Fail, &dear, &cheap), Verdict::Unsure, "좋아졌지만 세 배를 썼다");
    }
}
