// 화면의 글은 두 나라 말을 나란히 적는다. Chrome 의 말이 한국어가 아니면 영어다.
export const korean = chrome.i18n.getUILanguage().startsWith('ko');
export const t = (ko, en) => (korean ? ko : en);
