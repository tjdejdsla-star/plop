#if DEBUG
import SwiftUI

/// 눈으로 볼 때 쓰는 지어낸 글. 덩이의 갈래가 모두 들어 있다.
enum Sample {
    static let report = """
    # 동네 책방 가을 행사 정리

    지난 석 달의 자료를 모아 보니 **평일 저녁이 주말보다 많이 팔렸어요.** 손님은 줄지 않았는데 한 사람이 사는 책이 1.4권에서 1.9권으로 늘었고, 그 대부분이 `낭독회` 가 있던 날이었어요. 자세한 표는 [정리한 자료](https://example.com/books/autumn?view=1)에 있어요.

    > [!핵심] 낭독회를 한 달에 두 번으로 늘리면 같은 비용으로 매출이 가장 많이 올라요.

    ## 무엇을 봤나

    세 가지를 견줬어요. 숫자는 모두 영수증에서 뽑았고, 겹치는 손님은 한 번만 셌어요.

    1. 요일마다 팔린 권수
       - 월요일은 쉬는 날이라 뺐어요
       - 비 온 날은 따로 표시했어요
    2. 행사가 있던 날과 없던 날의 차이가 한 줄을 넘길 만큼 길어도 둘째 줄은 글자 아래에 가지런히 놓여야 해요
    3. 처음 온 손님이 다시 온 비율

    ### 요일별 판매

    | 요일 | 지난달 | 이번 달 | 바뀐 정도 |
    |:---|---:|---:|---:|
    | 화요일 | 128 | 143 | +11.7% |
    | 수요일 | 97 | 164 | +69.1% |
    | 목요일 | 1,102 | 1,250 | +13.4% |
    | 토요일 | 301 | 288 | -4.3% |

    수요일이 크게 늘어난 까닭은 *낭독회* 때문이에요. ~~날씨 탓~~이라고 생각했는데, 비 온 날을 빼고 봐도 같았어요.

    > 책을 사러 온 게 아니라 이야기를 들으러 왔다가 책을 샀어요.
    > — 어느 손님의 쪽지에서

    ### 할 일

    - [x] 영수증 옮겨 적기
    - [x] 겹치는 손님 빼기
    - [ ] 11월 낭독회 날짜 정하기
    - [ ] 안내문 다시 쓰기: 지금 것은 너무 길어서 끝까지 읽는 사람이 거의 없어요

    ## 어떻게 이어지나

    ```mermaid
    flowchart LR
    A[자료 모으기] --> B{낭독회가 있나}
    B -->|있음| C[행사 날로 묶기]
    B -->|없음| D[보통 날로 묶기]
    C --> E[견주기]
    D --> E
    E --> F([정리])
    ```

    ```flow
    안내문 쓰기: 한 장으로 줄여요 -> 날짜 정하기
      - 첫째 수요일
      - 셋째 수요일
    -> 문 앞에 붙이기
    ```

    ## 셈하는 법

    한 사람이 산 권수는 아래처럼 셌어요.

    $$ \\text{권수} = \\frac{\\text{팔린 책}}{\\text{손님}} \\times 1.0 $$

    ```swift
    /// 손님 한 사람이 산 권수
    func perVisitor(sold: Int, visitors: Int) -> Double {
        guard visitors > 0 else { return 0 }
        let name = "낭독회"
        return Double(sold) / Double(visitors) // 겹치는 손님은 이미 뺐다
    }
    ```

    ---

    ## 고른 까닭

    | 방법 | 드는 돈 | 좋은 점 | 아쉬운 점 |
    |---|---:|---|---|
    | 낭독회 늘리기 | 80,000원 | 이미 해 본 일이라 준비가 쉽고 단골이 좋아해요 | 자리가 스무 개뿐이라 더 많이 올 수는 없어요 |
    | 할인 행사 | 240,000원 | 처음 온 손님이 많아져요 | 끝나면 다시 오지 않는 사람이 많았어요 |

    ## 기술 메모

    `perVisitor` 는 정수 나눗셈을 피하려고 먼저 바꿔요.
    """

    static let extra = """
    ## 주고받는 차례

    ```mermaid
    sequenceDiagram
    participant A as 손님
    participant B as 책방
    participant C as 창고
    A->>B: 책이 있나요?
    B->>C: 재고 묻기
    C-->>B: 두 권 있어요
    Note over B: 따로 빼 두기
    B-->>A: 내일 찾으러 오세요
    ```

    ## 넓은 표

    | 지점 | 1월 | 2월 | 3월 | 4월 | 5월 | 6월 | 7월 | 8월 | 9월 | 10월 | 합계 |
    |---|---|---|---|---|---|---|---|---|---|---|---|
    | 언덕길 책방 | 1,204 | 1,180 | 1,322 | 1,290 | 1,401 | 1,388 | 1,012 | 998 | 1,276 | 1,450 | 12,521 |
    | 강가 책방 | 804 | 790 | 822 | 911 | 1,020 | 988 | 702 | 640 | 876 | 930 | 8,483 |

    ## 긴 코드

    ```python
    import json
    from pathlib import Path

    # 영수증을 읽는다
    def read(path: Path) -> list[dict]:
        with path.open() as f:
            return [json.loads(line) for line in f if line.strip()]

    class Visitor:
        def __init__(self, name: str):
            self.name = name
            self.books = []

        def add(self, book):
            self.books.append(book)
            return self

    def total(rows):
        count = 0
        for row in rows:
            count += row["sold"]
        return count

    def main():
        rows = read(Path("receipts.jsonl"))
        print(total(rows))
        print("끝")

    if __name__ == "__main__":
        main()
    ```

    #### 작은 제목
    - 점 하나
      - 안쪽 점
        - 더 안쪽 점은 이렇게 들어가요
      1. 안쪽 번호
      2. 둘째
    - 다음 점

      딸린 문단은 점의 글과 나란해요.

    10. 열째 항목
    11. 열한째 항목

    ```
    ┌────────┐    ┌────────┐
    │  손님  │ →  │  책방  │
    └────────┘    └────────┘
    ```

    H<sub>2</sub>O 와 E = mc<sup>2</sup>, <mark>형광펜</mark>, `let x = 1`, 메일은 hello@example.com 으로 주세요.

    ![책방의 가을 진열대](shelf.png)

    끝으로 https://example.com/very/long/path/to/a/page/that/keeps/going/on/and/on.html 을 봐 주세요.
    """

    /// 그림 대신 쓸 회색 판.
    nonisolated static func picture(_ size: CGSize) -> CGImage? {
        let w = 900, h = 520
        guard let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return nil }
        for i in 0..<9 {
            c.setFillColor(gray: 0.55 + CGFloat(i % 4) * 0.1, alpha: 1)
            c.fill(CGRect(x: i * 100, y: 0, width: 96, height: 300 + (i * 67) % 190))
        }
        return c.makeImage()
    }
}

#Preview("긴 글") { Page(Writing(Sample.report)) }
#Preview("나머지") { Page(Writing(Sample.extra)) }
#endif
