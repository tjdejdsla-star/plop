//! Mac 의 본체에 붙이는 이름표(Info.plist). 묶음이 아닌 실행 파일이라 파일 안(__info_plist)에 담는다.
//! 맡긴 일이 연 파일과 앱을 macOS 는 본체가 연 것으로 보고, 여기 적은 까닭을 보이며 묻는다. 까닭이 없으면 묻지도 않고 막는다.

/// (NS…UsageDescription 의 가운데, 까닭). 언어마다 나눠 둘 수 없는 자리라 두 말을 함께 적는다.
const WHY: [(&[&str], &str); 5] = [
    (
        &["DesktopFolder", "DocumentsFolder", "DownloadsFolder", "RemovableVolumes", "NetworkVolumes", "FileProviderDomain"],
        "맡긴 일을 하려고 이 안의 파일을 읽고 고쳐요.\nplop reads and edits these files for the work you hand off.",
    ),
    (&["AppleEvents"], "맡긴 일을 하려고 이 앱을 대신 다뤄요.\nplop works in this app for the work you hand off."),
    (
        &["Calendars", "CalendarsFullAccess", "Reminders", "RemindersFullAccess"],
        "맡긴 일을 하려고 일정과 할 일을 읽고 고쳐요.\nplop reads and edits your events and reminders for the work you hand off.",
    ),
    (&["Contacts", "PhotoLibrary"], "맡긴 일을 하려고 필요한 것을 찾아봐요.\nplop looks up what the work you hand off needs."),
    (&["LocalNetwork"], "같은 Wi-Fi 에 있는 iPhone 과 바로 이어요.\nplop connects straight to your iPhone on the same Wi-Fi."),
];

pub fn info(version: &str) -> String {
    let mut rows = vec![
        ("CFBundleIdentifier".to_string(), "app.plop.core"),
        ("CFBundleName".into(), "plop"),
        ("CFBundleDisplayName".into(), "plop"),
        ("CFBundleShortVersionString".into(), version),
        ("CFBundleVersion".into(), version),
    ];
    rows.extend(WHY.iter().flat_map(|(names, why)| names.iter().map(move |n| (format!("NS{n}UsageDescription"), *why))));
    let rows: String = rows.iter().map(|(k, v)| format!("<key>{k}</key><string>{v}</string>\n")).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\n{rows}\
         <key>NSBonjourServices</key><array><string>_plop._tcp</string></array>\n</dict></plist>\n"
    )
}
