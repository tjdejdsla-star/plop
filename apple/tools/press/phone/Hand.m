// 아이폰의 손. 시뮬레이터 안에서 도는 XCUITest 하나가 tools/press/press.py 의 말을 듣고 앱을 켜고, 보고, 진짜 손가락처럼 누른다.
// 말은 Mac 의 손(mac/Hand.swift)과 같다. 처음으로 되돌리기와 굴리기, 앱이 하려던 일은 앱 안의 귀(ear/Ear.m)가 맡는다.
#import <XCTest/XCTest.h>
#import <arpa/inet.h>
#import <objc/runtime.h>
#import <sys/socket.h>

// XCTest 가 스스로 쓰는 것들. 공개된 좌표 누르기는 누를 때마다 화면 나무를 통째로 다시 읽어 몇 배 느리다
@interface XCPointerEventPath : NSObject
- (instancetype)initForTouchAtPoint:(CGPoint)point offset:(double)offset;
- (instancetype)initForTextInput;
- (void)moveToPoint:(CGPoint)point atOffset:(double)offset;
- (void)liftUpAtOffset:(double)offset;
- (void)typeText:(NSString *)text atOffset:(double)offset typingSpeed:(NSUInteger)speed shouldRedact:(BOOL)hide;
@end
@interface XCSynthesizedEventRecord : NSObject
- (instancetype)initWithName:(NSString *)name interfaceOrientation:(UIInterfaceOrientation)way;
- (void)addPointerEventPath:(XCPointerEventPath *)path;
- (BOOL)synthesizeWithError:(NSError **)error;
@end

@interface Press : XCTestCase
@property (nonatomic) XCUIApplication *app;
@property (nonatomic) NSMutableArray<NSDictionary *> *nodes;
@property (nonatomic) NSInteger scrolls;
@property (nonatomic) CGRect window;
@property (nonatomic) NSString *log;
@end

static NSDictionary<NSNumber *, NSString *> *roles(void) {
    static NSDictionary *all;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        all = @{
            @(XCUIElementTypeButton): @"AXButton", @(XCUIElementTypeLink): @"AXLink", @(XCUIElementTypeSwitch): @"AXSwitch", @(XCUIElementTypeToggle): @"AXSwitch",
            @(XCUIElementTypeCheckBox): @"AXCheckBox", @(XCUIElementTypeRadioButton): @"AXRadioButton", @(XCUIElementTypePopUpButton): @"AXPopUpButton",
            @(XCUIElementTypeMenuButton): @"AXMenuButton", @(XCUIElementTypeMenuItem): @"AXButton", @(XCUIElementTypeSlider): @"AXSlider",
            @(XCUIElementTypeStepper): @"AXGroup", @(XCUIElementTypeTextField): @"AXTextField", @(XCUIElementTypeSecureTextField): @"AXTextField",
            @(XCUIElementTypeSearchField): @"AXTextField", @(XCUIElementTypeTextView): @"AXTextArea", @(XCUIElementTypeTab): @"AXTab",
            @(XCUIElementTypeStaticText): @"AXStaticText", @(XCUIElementTypeImage): @"AXImage", @(XCUIElementTypeCell): @"AXRow",
            @(XCUIElementTypeScrollView): @"AXScrollArea", @(XCUIElementTypeCollectionView): @"AXScrollArea", @(XCUIElementTypeTable): @"AXScrollArea",
            @(XCUIElementTypeAlert): @"AXSheet", @(XCUIElementTypeSheet): @"AXSheet", @(XCUIElementTypeNavigationBar): @"AXToolbar", @(XCUIElementTypeTabBar): @"AXTabGroup",
        };
    });
    return all;
}

static double real(double x) { return isfinite(x) ? x : 0; }

@implementation Press

- (void)setUp { self.continueAfterFailure = YES; }

/// 앱이 죽는 것도 우리가 적을 일이지 이 시험의 실패가 아니다. 실패로 남으면 XCTest 가 기기의 기록을 몇 분씩 모은다.
- (void)recordIssue:(XCTIssue *)issue {}

/// 앱이 가만히 있을 때까지 기다리는 것을 끈다. 도는 고리나 물방울이 있으면 끝없이 기다린다. 잠잠해졌는지는 우리가 본다.
- (void)stopWaiting {
    unsigned count = 0;
    Class type = NSClassFromString(@"XCUIApplicationProcess");
    Method *methods = class_copyMethodList(type, &count);
    for (unsigned i = 0; i < count; i++) {
        NSString *name = NSStringFromSelector(method_getName(methods[i]));
        if ([name hasPrefix:@"waitForQuiescence"]) method_setImplementation(methods[i], imp_implementationWithBlock(^(id me) {}));
    }
    free(methods);
}

- (void)testPress {
    [self stopWaiting];
    NSDictionary *env = NSProcessInfo.processInfo.environment;
    self.app = [[XCUIApplication alloc] initWithBundleIdentifier:env[@"PRESS_APP"]];
    int line = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in there = {.sin_family = AF_INET, .sin_port = htons([env[@"PRESS_PORT"] intValue]), .sin_addr.s_addr = inet_addr("127.0.0.1")};
    if (connect(line, (struct sockaddr *)&there, sizeof there)) return XCTFail(@"부르는 쪽이 없어요");
    [self tell:@{@"hello": @"hand"} to:line];
    NSMutableData *left = [NSMutableData data];
    char piece[65536];
    while (true) {
        ssize_t count = recv(line, piece, sizeof piece, 0);
        if (count <= 0) return;
        [left appendBytes:piece length:count];
        NSRange end;
        while ((end = [left rangeOfData:[NSData dataWithBytes:"\n" length:1] options:0 range:NSMakeRange(0, left.length)]).location != NSNotFound) {
            NSDictionary *order = [NSJSONSerialization JSONObjectWithData:[left subdataWithRange:NSMakeRange(0, end.location)] options:0 error:nil];
            [left replaceBytesInRange:NSMakeRange(0, end.location + 1) withBytes:NULL length:0];
            if ([order[@"do"] isEqual:@"bye"]) return [self tell:@{@"ok": @YES} to:line];
            @autoreleasepool {
                NSDictionary *answer;
                @try { answer = [self run:order[@"do"] with:order]; } @catch (NSException *why) { answer = @{@"error": why.reason ?: why.name}; }
                [self tell:answer to:line];
            }
        }
    }
}

- (void)tell:(NSDictionary *)answer to:(int)line {
    NSMutableData *data = [[NSJSONSerialization dataWithJSONObject:answer options:0 error:nil] mutableCopy];
    [data appendBytes:"\n" length:1];
    for (NSUInteger sent = 0; sent < data.length;) {
        ssize_t count = send(line, (const char *)data.bytes + sent, data.length - sent, 0);
        if (count <= 0) return;
        sent += count;
    }
}

- (NSDictionary *)run:(NSString *)name with:(NSDictionary *)order {
    CGPoint spot = CGPointMake([order[@"x"] doubleValue], [order[@"y"] doubleValue]);
    CGPoint to = CGPointMake([order[@"x2"] doubleValue], [order[@"y2"] doubleValue]);
    if ([name isEqual:@"open"]) return [self open:order];
    if ([name isEqual:@"look"]) return [self look];
    if ([name isEqual:@"settle"]) return [self settleLeast:[order[@"least"] doubleValue] / 1000 most:[order[@"most"] doubleValue] / 1000];
    if ([name isEqual:@"tap"]) return [self press:spot for:0.05 to:nil over:0];
    if ([name isEqual:@"double"]) return [self pressTwice:spot];
    if ([name isEqual:@"right"]) return [self press:spot for:0.9 to:nil over:0];
    if ([name isEqual:@"drag"]) return [self press:spot for:0.05 to:@(to) over:0.35];
    // 끌어 옮기기는 들릴 때까지 누르고 있다가 움직이고, 놓을 자리에서 잠깐 머문다
    if ([name isEqual:@"carry"]) return [self press:spot for:0.8 to:@(to) over:0.8];
    if ([name isEqual:@"type"]) return [self type:order[@"text"]];
    if ([name isEqual:@"key"]) return [self type:@"\n"];
    if ([name isEqual:@"refuse"]) return [self refuse];
    if ([name isEqual:@"picture"]) return @{@"ok": @([XCUIScreen.mainScreen.screenshot.PNGRepresentation writeToFile:order[@"file"] atomically:YES])};
    return @{@"error": [@"모르는 말 " stringByAppendingString:name]};
}

- (NSDictionary *)open:(NSDictionary *)order {
    self.app.launchArguments = order[@"args"];
    self.app.launchEnvironment = order[@"env"];
    [self.app launch];
    return @{@"ok": @(self.app.state == XCUIApplicationStateRunningForeground)};
}

/// 앱 위에 뜬 시스템의 물음(허용 창)을 거절하고 무엇이었는지 돌려준다. 그대로 두면 그 뒤의 누르기가 모두 막힌다.
- (NSDictionary *)refuse {
    XCUIApplication *board = [[XCUIApplication alloc] initWithBundleIdentifier:@"com.apple.springboard"];
    XCUIElement *ask = board.alerts.firstMatch;
    BOOL isAlert = ask.exists;
    // 달력처럼 그림이 든 물음은 alert 로 읽히지 않는다. 허용은 하지 않는다
    NSPredicate *no = [NSPredicate predicateWithFormat:@"label IN %@", @[@"허용 안 함", @"허용 안함", @"Don’t Allow", @"Don't Allow", @"취소", @"Cancel", @"나중에", @"Not Now"]];
    XCUIElement *away = [(isAlert ? ask : board).buttons matchingPredicate:no].firstMatch;
    if (!isAlert && !away.exists) return @{@"seen": [board.debugDescription substringToIndex:MIN(board.debugDescription.length, 6000)]};
    NSString *words = isAlert ? ask.label : [board.staticTexts.firstMatch label];
    [away.exists ? away : ask.buttons.firstMatch tap];
    return @{@"ask": words ?: @"무언가를 물음"};
}

// MARK: 누르기

- (NSDictionary *)press:(CGPoint)spot for:(double)hold to:(NSValue *)end over:(double)time {
    XCPointerEventPath *path = [[NSClassFromString(@"XCPointerEventPath") alloc] initForTouchAtPoint:spot offset:0];
    double at = hold;
    if (end) {
        CGPoint far = end.CGPointValue;
        for (int step = 1; step <= 15; step++) {
            double part = step / 15.0;
            [path moveToPoint:CGPointMake(spot.x + (far.x - spot.x) * part, spot.y + (far.y - spot.y) * part) atOffset:hold + time * part];
        }
        at = hold + time + (hold > 0.5 ? 0.5 : 0.05);
    }
    [path liftUpAtOffset:at];
    return [self send:path named:@"press"];
}

- (NSDictionary *)pressTwice:(CGPoint)spot {
    // 따로 보내면 사이가 벌어져 두 번 누른 것이 되지 않는다. 한 번에 보낸다
    XCSynthesizedEventRecord *event = [[NSClassFromString(@"XCSynthesizedEventRecord") alloc] initWithName:@"twice" interfaceOrientation:UIInterfaceOrientationPortrait];
    for (int turn = 0; turn < 2; turn++) {
        XCPointerEventPath *path = [[NSClassFromString(@"XCPointerEventPath") alloc] initForTouchAtPoint:spot offset:turn * 0.16];
        [path liftUpAtOffset:turn * 0.16 + 0.05];
        [event addPointerEventPath:path];
    }
    NSError *why;
    return [event synthesizeWithError:&why] ? @{@"ok": @YES} : @{@"error": why.localizedDescription ?: @"누르지 못함"};
}

- (NSDictionary *)type:(NSString *)text {
    XCPointerEventPath *path = [[NSClassFromString(@"XCPointerEventPath") alloc] initForTextInput];
    [path typeText:text atOffset:0 typingSpeed:60 shouldRedact:NO];
    return [self send:path named:@"type"];
}

- (NSDictionary *)send:(XCPointerEventPath *)path named:(NSString *)name {
    XCSynthesizedEventRecord *event = [[NSClassFromString(@"XCSynthesizedEventRecord") alloc] initWithName:name interfaceOrientation:UIInterfaceOrientationPortrait];
    [event addPointerEventPath:path];
    NSError *why;
    return [event synthesizeWithError:&why] ? @{@"ok": @YES} : @{@"error": why.localizedDescription ?: @"누르지 못함"};
}

// MARK: 보기

- (NSDictionary *)look {
    if (self.app.state == XCUIApplicationStateNotRunning) return @{@"gone": @YES};
    self.nodes = [NSMutableArray array];
    self.scrolls = 0;
    NSError *why;
    id<XCUIElementSnapshot> root = [self.app snapshotWithError:&why];
    if (!root) return self.app.state == XCUIApplicationStateNotRunning ? @{@"gone": @YES} : @{@"nodes": @[], @"error": why.localizedDescription ?: @""};
    self.window = root.frame;
    [self walk:root up:-1 scroll:-1 clip:root.frame part:@""];
    BOOL isAway = self.app.state != XCUIApplicationStateRunningForeground;
    return @{
        @"nodes": self.nodes, @"menu": @[], @"away": @(isAway),
        @"windows": @[@{@"n": @0, @"w": @(self.window.size.width), @"h": @(self.window.size.height), @"title": @""}],
    };
}

/// 글자판의 글쇠는 우리 단추가 아니다. 올라왔다는 것만 적는다.
- (void)walk:(id<XCUIElementSnapshot>)it up:(NSInteger)up scroll:(NSInteger)scroll clip:(CGRect)clip part:(NSString *)part {
    if (self.nodes.count > 3000) return;
    XCUIElementType type = it.elementType;
    if (type == XCUIElementTypeStatusBar || type == XCUIElementTypeScrollBar) return;
    NSInteger here = self.nodes.count;
    CGRect box = it.frame;
    NSArray<id<XCUIElementSnapshot>> *children = it.children;
    // 스위치는 줄 전체와 그 안의 진짜 스위치, 둘로 나온다. 이름은 줄의 것을, 자리는 진짜의 것을 쓴다
    if (type == XCUIElementTypeSwitch) {
        for (id<XCUIElementSnapshot> child in children) if (child.elementType == XCUIElementTypeSwitch) box = child.frame, children = @[];
    }
    if (type == XCUIElementTypeTabBar) part = @"tab";
    NSString *role = roles()[@(type)] ?: @"AXGroup";
    if (type == XCUIElementTypeKeyboard) role = @"AXKeyboard";
    // 줄 표시를 머리글로 읽는 것은 나무에 따로 나오지 않는다. 위 막대의 글을 화면의 이름으로 본다
    if ([part isEqual:@"bar"] && type == XCUIElementTypeStaticText) role = @"AXHeading";
    if (type == XCUIElementTypeNavigationBar) part = @"bar";
    BOOL isSeen = CGRectContainsPoint(CGRectInset(clip, -1, -1), CGPointMake(CGRectGetMidX(box), CGRectGetMidY(box))) && !CGRectIsEmpty(box);
    BOOL isScroll = [role isEqual:@"AXScrollArea"];
    if (isScroll) scroll = self.scrolls++;
    [self.nodes addObject:@{
        @"r": role, @"s": part, @"l": type == XCUIElementTypeKeyboard ? @"글자판" : it.label ?: @"", @"t": it.title ?: @"", @"v": it.value ? [NSString stringWithFormat:@"%@", it.value] : @"",
        @"h": @"", @"p": it.placeholderValue ?: @"", @"f": @[@(real(box.origin.x)), @(real(box.origin.y)), @(real(box.size.width)), @(real(box.size.height))],
        @"e": @(it.isEnabled), @"c": @(it.isSelected), @"o": @(it.hasFocus), @"a": @[], @"x": @[], @"id": it.identifier ?: @"",
        @"i": @(here), @"u": @(up), @"w": @0, @"z": @(scroll), @"y": @(isSeen), @"scroll": @(isScroll),
    }];
    if (type == XCUIElementTypeKeyboard) return;
    if (isScroll) clip = CGRectIntersection(clip, box);
    for (id<XCUIElementSnapshot> child in children) [self walk:child up:here scroll:scroll clip:clip part:part];
}

/// 보이는 것이 잠깐 그대로일 때까지.
- (NSDictionary *)settleLeast:(double)least most:(double)most {
    NSTimeInterval start = NSProcessInfo.processInfo.systemUptime, since = start;
    NSData *last;
    NSDictionary *seen = [self look];
    while (NSProcessInfo.processInfo.systemUptime - start < most && !seen[@"gone"]) {
        NSData *now = [NSJSONSerialization dataWithJSONObject:seen[@"nodes"] options:0 error:nil];
        NSTimeInterval clock = NSProcessInfo.processInfo.systemUptime;
        if (![now isEqual:last]) last = now, since = clock;
        else if (clock - start > least && clock - since > 0.15) break;
        [NSThread sleepForTimeInterval:0.03];
        seen = [self look];
    }
    return seen;
}

@end
