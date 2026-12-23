// 시험판 아이폰 앱에 끼우는 귀(DYLD_INSERT_LIBRARIES, 시뮬레이터에서만). 앱의 코드는 건드리지 않는다.
// 처음 모습으로 되돌리기, 굴리기, 앱이 밖으로 하려던 일과 멈춘 시간을 맡는다. 누르기와 보기는 phone/Hand.m 이 한다.
#import <QuartzCore/QuartzCore.h>
#import <UIKit/UIKit.h>
#import <arpa/inet.h>
#import <objc/runtime.h>
#import <sys/socket.h>

static int line = -1;
static NSMutableArray<NSString *> *notes;
static double worst;  // ms
static NSInteger copies;

static void note(NSString *what) {
    dispatch_async(dispatch_get_main_queue(), ^{ [notes addObject:what]; });
}

static void turn(Class type, NSString *name, BOOL ofClass, id block) {
    SEL which = NSSelectorFromString(name);
    Method method = type ? (ofClass ? class_getClassMethod(type, which) : class_getInstanceMethod(type, which)) : NULL;
    if (method) class_replaceMethod(ofClass ? object_getClass(type) : type, which, imp_implementationWithBlock(block), method_getTypeEncoding(method));
}

/// 앱 밖으로 나가거나 허용을 묻는 길을 막고 무엇을 하려 했는지만 적는다.
static void shutOutside(void) {
    turn(UIApplication.class, @"openURL:options:completionHandler:", NO, ^(id me, NSURL *url, id how, void (^done)(BOOL)) {
        note([@"열기 " stringByAppendingString:url.absoluteString ?: @""]);
        if (done) done(YES);
    });
    Class bell = NSClassFromString(@"UNUserNotificationCenter");
    turn(bell, @"requestAuthorizationWithOptions:completionHandler:", NO, ^(id me, NSUInteger what, void (^done)(BOOL, NSError *)) {
        note(@"알림 허용 묻기");
        if (done) done(YES, nil);
    });
    turn(bell, @"addNotificationRequest:withCompletionHandler:", NO, ^(id me, id what, void (^done)(NSError *)) {
        note(@"알림 띄우기");
        if (done) done(nil);
    });
    turn(NSClassFromString(@"AVCaptureDevice"), @"requestAccessForMediaType:completionHandler:", YES, ^(id me, NSString *kind, void (^done)(BOOL)) {
        note([@"마이크·카메라 허용 묻기 " stringByAppendingString:kind]);
        if (done) done(NO);
    });
    turn(NSClassFromString(@"SFSpeechRecognizer"), @"requestAuthorization:", YES, ^(id me, void (^done)(NSInteger)) {
        note(@"말 받아쓰기 허용 묻기");
        if (done) done(1);
    });
    turn(NSClassFromString(@"LAContext"), @"evaluatePolicy:localizedReason:reply:", NO, ^(id me, NSInteger policy, NSString *why, void (^done)(BOOL, NSError *)) {
        note(@"얼굴 확인");
        if (done) done(YES, nil);
    });
}

static UIWindow *front(void) {
    UIWindow *first;
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class]) continue;
        for (UIWindow *window in ((UIWindowScene *)scene).windows) {
            if (window.isKeyWindow) return window;
            first = first ?: window;
        }
    }
    return first;
}

static void gather(UIView *view, NSMutableArray<UIScrollView *> *found) {
    if (view.isHidden || view.alpha < 0.01) return;
    if ([view isKindOfClass:UIScrollView.class] && ![view isKindOfClass:UITextView.class]) [found addObject:(UIScrollView *)view];
    for (UIView *child in view.subviews) gather(child, found);
}

static NSArray<UIScrollView *> *scrolls(void) {
    NSMutableArray *found = [NSMutableArray array];
    if (front()) gather(front(), found);
    return found;
}

/// 두루마리마다 창에서의 자리와 [본 데, 온 높이, 보이는 높이, 왼쪽, 온 너비, 보이는 너비]. 막대에 가린 만큼은 뺀다.
static NSDictionary *area(UIScrollView *view) {
    CGRect box = [view convertRect:view.bounds toView:nil];
    UIEdgeInsets in = view.adjustedContentInset;
    CGPoint at = view.contentOffset;
    CGSize seen = view.bounds.size, whole = view.contentSize;
    return @{
        @"f": @[@(box.origin.x), @(box.origin.y + in.top), @(box.size.width), @(box.size.height - in.top - in.bottom)],
        @"g": @[@(at.y + in.top), @(whole.height), @(seen.height - in.top - in.bottom), @(at.x + in.left), @(whole.width), @(seen.width - in.left - in.right)],
        @"box": @[@(box.origin.x), @(box.origin.y), @(box.size.width), @(box.size.height)],
    };
}

static NSDictionary *scroll(NSDictionary *order) {
    NSArray<UIScrollView *> *all = scrolls();
    NSUInteger at = [order[@"k"] unsignedIntegerValue];
    if (at >= all.count) return @{@"error": @"그런 두루마리가 없어요"};
    UIScrollView *view = all[at];
    UIEdgeInsets in = view.adjustedContentInset;
    double y = [order[@"y"] doubleValue] - in.top, x = [order[@"x"] doubleValue] - in.left;
    y = MAX(-in.top, MIN(y, view.contentSize.height + in.bottom - view.bounds.size.height));
    x = MAX(-in.left, MIN(x, view.contentSize.width + in.right - view.bounds.size.width));
    [view setContentOffset:CGPointMake(x, y) animated:NO];
    [view layoutIfNeeded];
    return @{@"y": @(view.contentOffset.y + in.top), @"x": @(view.contentOffset.x + in.left)};
}

static NSDictionary *run(NSDictionary *order) {
    NSString *name = order[@"do"];
    if ([name isEqual:@"rest"] || [name isEqual:@"again"]) {
        [front() endEditing:YES];
        // 화면이 기억해 둔 것(고른 거르개, 펼친 묶음)도 처음으로
        if ([name isEqual:@"again"]) [NSUserDefaults.standardUserDefaults removePersistentDomainForName:NSBundle.mainBundle.bundleIdentifier];
        [NSNotificationCenter.defaultCenter postNotificationName:[@"press." stringByAppendingString:name] object:nil];
        return @{@"ok": @YES};
    }
    if ([name isEqual:@"mark"]) {
        worst = 0;
        return @{@"ok": @YES};
    }
    if ([name isEqual:@"scroll"]) return scroll(order);
    // notes: 그사이 적은 것과 두루마리들
    NSMutableArray *areas = [NSMutableArray array];
    for (UIScrollView *view in scrolls()) [areas addObject:area(view)];
    NSInteger now = UIPasteboard.generalPasteboard.changeCount;
    NSDictionary *answer = @{
        @"notes": [notes copy], @"stall": @(worst), @"areas": areas, @"copies": @(now), @"copied": now != copies ? UIPasteboard.generalPasteboard.string ?: @"" : @"",
    };
    [notes removeAllObjects];
    return answer;
}

/// 메인 스레드가 가장 오래 답하지 않은 시간.
static void watch(void) {
    while (true) {
        double start = CACurrentMediaTime();
        dispatch_semaphore_t back = dispatch_semaphore_create(0);
        dispatch_async(dispatch_get_main_queue(), ^{
            worst = MAX(worst, (CACurrentMediaTime() - start) * 1000);
            dispatch_semaphore_signal(back);
        });
        dispatch_semaphore_wait(back, DISPATCH_TIME_FOREVER);
        usleep(8000);
    }
}

static void hear(void) {
    NSMutableData *left = [NSMutableData data];
    char piece[65536];
    ssize_t count;
    while ((count = recv(line, piece, sizeof piece, 0)) > 0) {
        [left appendBytes:piece length:count];
        NSRange end;
        while ((end = [left rangeOfData:[NSData dataWithBytes:"\n" length:1] options:0 range:NSMakeRange(0, left.length)]).location != NSNotFound) {
            NSDictionary *order = [NSJSONSerialization JSONObjectWithData:[left subdataWithRange:NSMakeRange(0, end.location)] options:0 error:nil];
            [left replaceBytesInRange:NSMakeRange(0, end.location + 1) withBytes:NULL length:0];
            __block NSMutableData *answer;
            dispatch_sync(dispatch_get_main_queue(), ^{ answer = [[NSJSONSerialization dataWithJSONObject:run(order) options:0 error:nil] mutableCopy]; });
            [answer appendBytes:"\n" length:1];
            for (NSUInteger sent = 0; sent < answer.length;) {
                ssize_t some = send(line, (const char *)answer.bytes + sent, answer.length - sent, 0);
                if (some <= 0) return;
                sent += some;
            }
        }
    }
}

__attribute__((constructor)) static void begin(void) {
    const char *port = getenv("PRESS_PORT"), *log = getenv("PRESS_LOG");
    if (!port) return;
    unsetenv("DYLD_INSERT_LIBRARIES");
    // 죽으며 남기는 말을 부른 쪽이 읽게
    if (log && freopen(log, "w", stderr)) setvbuf(stderr, NULL, _IONBF, 0);
    notes = [NSMutableArray array];
    @autoreleasepool { shutOutside(); }
    line = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in there = {.sin_family = AF_INET, .sin_port = htons(atoi(port)), .sin_addr.s_addr = inet_addr("127.0.0.1")};
    if (connect(line, (struct sockaddr *)&there, sizeof there)) return;
    // 인사는 앱이 돌기 시작한 뒤에. 그 전에는 물어도 답할 것이 없다
    dispatch_async(dispatch_get_main_queue(), ^{
        copies = UIPasteboard.generalPasteboard.changeCount;
        const char *hello = "{\"hello\":\"ear\"}\n";
        send(line, hello, strlen(hello), 0);
        [NSThread detachNewThreadWithBlock:^{ hear(); }];
        [NSThread detachNewThreadWithBlock:^{ watch(); }];
    });
}
