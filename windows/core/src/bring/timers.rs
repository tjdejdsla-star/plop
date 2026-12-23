//! 이 PC 에 이미 걸어 둔 되풀이를 읽는다: 작업 스케줄러, launchd, crontab(server/bridges.py). 바꾸지 않는다.
//! 날마다나 요일마다 한 번 도는 것만 옮긴다. 그보다 복잡한 것과 프로그램들이 스스로 걸어 둔 것은 뺀다.
use crate::os::{self, Timetable};
use crate::threads::text::rx;
use crate::util::*;

const DAYS: [char; 7] = ['일', '월', '화', '수', '목', '금', '토'];

rx!(CRON, r"^\s*(\d{1,2})\s+(\d{1,2})\s+\*\s+\*\s+([\d,\-*]+)\s+(\S.*)$");
// 앱이 제 새 판을 찾는 것, 운영체제의 것, plop 의 것
rx!(APPS, r"(?i)update|microsoft|onedrive|google|adobe|nvidia|intel|apple|homebrew|plop");
rx!(CLOCK, r"T(\d{2}):(\d{2})");
rx!(TASK, r"(?s)<!--\s*\\([^\\]+?)\s*-->\s*(<Task\b.*?</Task>)");
rx!(TRIGGER, r"(?s)<CalendarTrigger\b.*?</CalendarTrigger>");
rx!(WEEKDAY, r"<(Sun|Mon|Tues|Wednes|Thurs|Fri|Satur)day\s*/>");
rx!(EXEC, r"(?s)<Command>(.*?)</Command>(?:\s*<Arguments>(.*?)</Arguments>)?");
rx!(CALENDAR, r"(?s)<key>StartCalendarInterval</key>\s*(?:<array>\s*)?<dict>(.*?)</dict>");
rx!(NUMBER, r"<key>(Hour|Minute|Weekday|Day|Month)</key>\s*<integer>(\d+)</integer>");
rx!(ARGS, r"(?s)<key>ProgramArguments</key>\s*<array>(.*?)</array>|<key>Program</key>\s*(<string>.*?</string>)");
rx!(STRING, r"(?s)<string>(.*?)</string>");

/// 되풀이 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Timer {
    /// "평일 08:30" 처럼 예약이 읽는 말
    pub when: String,
    pub run: String,
    pub from: String,
}

pub fn all() -> Vec<Timer> {
    // 시험에서는 이 PC 의 것을 읽지 않는다
    let tables = if cfg!(test) { vec![] } else { os::timetables() };
    tables.iter().flat_map(read).collect()
}

pub fn read(t: &Timetable) -> Vec<Timer> {
    match t {
        Timetable::Cron(text) => text.lines().filter_map(cron).collect(),
        Timetable::Launchd(name, text) => launchd(name, text).into_iter().collect(),
        Timetable::Tasks(text) => TASK.captures_iter(text).filter_map(|c| task(&plain(&c[1]), &c[2])).collect(),
    }
}

/// 요일 번호들(0 은 일요일)과 시각을 말로.
fn when(days: &[u32], hour: u32, minute: u32) -> Option<String> {
    let mut days = days.to_vec();
    days.sort_unstable();
    days.dedup();
    let day = match days.as_slice() {
        [] | [0, 1, 2, 3, 4, 5, 6] => "매일".to_string(),
        [1, 2, 3, 4, 5] => "평일".into(),
        [0, 6] => "주말".into(),
        some => format!("매주 {}요일", some.iter().map(|d| DAYS[*d as usize % 7]).collect::<String>()),
    };
    (hour < 24 && minute < 60).then(|| format!("{day} {hour:02}:{minute:02}"))
}

fn timer(when: String, run: &str, from: String) -> Option<Timer> {
    let run = cut(&one_line(run), 160);
    (!run.is_empty() && !APPS.is_match(&run)).then_some(Timer { when, run, from })
}

/// 7 도 일요일로 적는다.
fn cron_days(field: &str) -> Option<Vec<u32>> {
    if field == "*" {
        return Some(vec![]);
    }
    let one = |s: &str| s.parse::<u32>().ok().filter(|d| *d <= 7);
    let mut out = vec![];
    for part in field.split(',') {
        match part.split_once('-') {
            Some((a, b)) => out.extend(one(a)?..=one(b)?),
            None => out.push(one(part)?),
        }
    }
    Some(out.into_iter().map(|d| d % 7).collect())
}

fn cron(line: &str) -> Option<Timer> {
    let c = CRON.captures(line)?;
    timer(when(&cron_days(&c[3])?, c[2].parse().ok()?, c[1].parse().ok()?)?, &c[4], "crontab".into())
}

fn launchd(name: &str, text: &str) -> Option<Timer> {
    if APPS.is_match(name) {
        return None;
    }
    let calendar = CALENDAR.captures(text)?;
    let at = |k: &str| NUMBER.captures_iter(&calendar[1]).find(|c| &c[1] == k).and_then(|c| c[2].parse::<u32>().ok());
    if at("Day").or(at("Month")).is_some() {
        return None;
    }
    let days: Vec<u32> = at("Weekday").map(|d| d % 7).into_iter().collect();
    let args = ARGS.captures(text)?;
    let words: Vec<String> = STRING.captures_iter(args.get(1).or(args.get(2))?.as_str()).map(|c| plain(&c[1])).collect();
    timer(when(&days, at("Hour")?, at("Minute").unwrap_or(0))?, &words.join(" "), format!("launchd {}", head(name, 40)))
}

/// 작업 스케줄러의 맨 위 칸에 사람이 만든 작업 하나.
fn task(name: &str, xml: &str) -> Option<Timer> {
    if APPS.is_match(name) || xml.contains("<Enabled>false</Enabled>") {
        return None;
    }
    let trigger = TRIGGER.find(xml)?.as_str();
    let daily = trigger.contains("<DaysInterval>1</DaysInterval>");
    let weekly = trigger.contains("<WeeksInterval>1</WeeksInterval>") || (trigger.contains("<ScheduleByWeek>") && !trigger.contains("<WeeksInterval>"));
    let names = ["Sun", "Mon", "Tues", "Wednes", "Thurs", "Fri", "Satur"];
    let days: Vec<u32> = WEEKDAY.captures_iter(trigger).filter_map(|c| names.iter().position(|n| *n == &c[1])).map(|i| i as u32).collect();
    if !daily && !(weekly && !days.is_empty()) {
        return None;
    }
    let (clock, exec) = (CLOCK.captures(trigger)?, EXEC.captures(xml)?);
    let run = format!("{} {}", plain(&exec[1]), exec.get(2).map(|a| plain(a.as_str())).unwrap_or_default());
    timer(when(&days, clock[1].parse().ok()?, clock[2].parse().ok()?)?, &run, format!("작업 스케줄러 {}", head(name, 40)))
}

/// XML 이 바꿔 적은 글자를 되돌린다.
fn plain(xml: &str) -> String {
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")].iter().fold(xml.trim().to_string(), |t, (a, b)| t.replace(a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(t: Timetable) -> Vec<(String, String)> {
        let all = read(&t);
        assert!(all.iter().all(|t| crate::schedule::reads_when(&t.when)), "예약이 읽을 수 있는 말이어야 한다: {all:?}");
        all.into_iter().map(|t| (t.when, t.run)).collect()
    }

    fn rows(want: &[(&str, &str)]) -> Vec<(String, String)> {
        want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn a_crontab_becomes_times_a_schedule_can_read() {
        let text = "MAILTO=me\n# 0 1 * * * old\n30 8 * * 1-5 ~/bin/brief.sh\n0 22 * * * tar czf a.tgz notes\n5 7 * * 1,3 run.sh\n0 9 * * 7 week.sh\n0 9 1 * * monthly.sh\n*/5 * * * * poll.sh\n0 3 * * * plop-backup\n";
        let want = rows(&[
            ("평일 08:30", "~/bin/brief.sh"),
            ("매일 22:00", "tar czf a.tgz notes"),
            ("매주 월수요일 07:05", "run.sh"),
            ("매주 일요일 09:00", "week.sh"),
        ]);
        assert_eq!(seen(Timetable::Cron(text.into())), want);
    }

    #[test]
    fn a_launch_agent_with_a_clock_is_read() {
        let text = |inner: &str| {
            format!("<plist><dict><key>Label</key><string>me.sync</string><key>ProgramArguments</key><array><string>/bin/sh</string><string>a &amp; b.sh</string></array><key>StartCalendarInterval</key><dict>{inner}</dict></dict></plist>")
        };
        let at = |name: &str, inner: &str| seen(Timetable::Launchd(name.into(), text(inner)));
        let hour = "<key>Hour</key><integer>7</integer>";
        assert_eq!(at("me.sync", hour), rows(&[("매일 07:00", "/bin/sh a & b.sh")]));
        assert_eq!(at("me.sync", &format!("{hour}<key>Weekday</key><integer>1</integer>"))[0].0, "매주 월요일 07:00");
        assert!(at("me.sync", &format!("{hour}<key>Day</key><integer>1</integer>")).is_empty(), "달마다 도는 것은 옮기지 않는다");
        assert!(at("com.google.keystone", hour).is_empty());
    }

    #[test]
    fn only_tasks_a_person_made_are_read_from_the_task_scheduler() {
        let task = |name: &str, when: &str, run: &str| {
            format!("<!-- \\{name} -->\n<Task version=\"1.2\"><Triggers><CalendarTrigger><StartBoundary>2026-01-02T08:30:00</StartBoundary>{when}</CalendarTrigger></Triggers><Actions><Exec><Command>{run}</Command><Arguments>/all &quot;D:\\b&quot;</Arguments></Exec></Actions></Task>\n")
        };
        let daily = "<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>";
        let week = "<ScheduleByWeek><WeeksInterval>1</WeeksInterval><DaysOfWeek><Monday /><Friday /></DaysOfWeek></ScheduleByWeek>";
        let text = [
            task("백업", daily, r"C:\tools\backup.cmd"),
            task("주간", week, r"D:\week.bat"),
            task("GoogleUpdater", daily, "a.exe"),
            task("Microsoft\\Windows\\Defrag", daily, "defrag.exe"),
            task("격일", "<ScheduleByDay><DaysInterval>2</DaysInterval></ScheduleByDay>", "b.exe"),
        ];
        let want = rows(&[("매일 08:30", "C:\\tools\\backup.cmd /all \"D:\\b\""), ("매주 월금요일 08:30", "D:\\week.bat /all \"D:\\b\"")]);
        assert_eq!(seen(Timetable::Tasks(format!("<?xml version=\"1.0\"?><Tasks>\n{}</Tasks>", text.concat()))), want);
    }
}
