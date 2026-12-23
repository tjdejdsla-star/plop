import PlopData

/// 둘러보기에 들어 있는 지어낸 하루의 영어. 한국어 글을 열쇠로 찾는다.
enum SampleWords {
    static func english(_ json: JSON) -> JSON {
        switch json {
        case .string(let text): .string(words[text] ?? text)
        case .array(let items): .array(items.map(english))
        case .object(let fields): .object(fields.mapValues(english))
        default: json
        }
    }

    private static let words: [String: String] = [
        "겨울 여행 일정 짜기": "Plan the winter trip",
        "강릉 1박 2일 일정 짜 줘": "Plan an overnight trip to the coast",
        "여행": "Trips",
        "기차 시간을 맞춰 보는 중": "Lining up the train times",
        "갈 곳 고르기": "Pick the places",
        "기차 시간 맞추기": "Line up the trains",
        "하루씩 나누기": "Split it by day",
        "가계부 표 정리": "Tidy the budget sheet",
        "살림": "Home",
        "책 목록에 표지 붙이기": "Add covers to the book list",
        "앞의 일이 끝나면 시작해요": "Starts when the one before it is done",
        "사진 이름 바꾸기": "Rename the photos",
        "사진 폴더를 찾지 못했어요": "I couldn’t find the photo folder",
        "파일": "File",
        "가계부 표를 고쳐 쓸까요?": "Can I edit the budget sheet?",
        "빈칸을 채우려고 해요": "I’d like to fill in the blanks",
        "전등 고르기": "Choose a lamp",
        "거실에 맞는 전등 세 가지를 골랐어요": "I picked three lamps for the living room",
        "밝기만 견줌": "Compared brightness only",
        "크기와 값도 함께 견줬어요": "Compared size and price too",
        "배송 날짜는 확인하지 못했어요": "I couldn’t check the delivery dates",
        "더 싼 것도 찾기": "Find cheaper ones",
        "더 싼 것도 찾아 줘": "Find cheaper ones too",
        "이번 주말에 갈 만한 데 있어?": "Anywhere nice to go this weekend?",
        "바다가 보고 싶다면 강릉이 좋아요. 기차로 두 시간이면 닿고, 겨울에는 한적해요.":
            "If you want the sea, try the east coast. It’s two hours by train and quiet in winter.",
        "그럼 1박 2일로 일정 짜 줘": "Then plan one night there",
        "여행 스레드에서 일정을 짜고 있어요": "I’m planning it in the trip thread",
        "겨울 여행": "Winter trip",
        "가계부": "Budget",
        "이번만": "Just once",
        "늘": "Always",
        "거절": "Deny",
        "아침에 날씨 알려 주기": "Morning weather",
        "매일 07:30": "Every day at 07:30",
        "세 가지를 골랐어요": "Picked three",
        "책 목록": "Book list",
        "서른두 권을 모았어요": "Thirty-two books so far",
        "표지도 붙여 줘": "Add the covers too",
        "새 판이 나왔어요": "A new version is out",
        "일정 짜는 중": "Planning",
        "가계부 빈칸 좀 채워 줘": "Fill in the blanks in my budget",
        "가고 싶은 곳과 일정": "Places to go and plans",
        "집에서 쓰는 것들": "Things for the house",
        "겨울 바다 산책길": "Winter walks by the sea",
        "바람이 적은 길 다섯 곳": "Five paths out of the wind",
        "여행 일정에 넣기": "Add it to the trip",
        "숙소에서 걸어갈 수 있어요": "You can walk there from where you stay",
        "전등은 따뜻한 색으로": "Warm light for the lamp",
    ]
}
