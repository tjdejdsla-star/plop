// 시험판 앱에 끼워 넣는 것의 첫머리(DYLD_INSERT_LIBRARIES). 앱의 코드는 건드리지 않는다.
// 여기서는 앱이 자기 창 밖으로 손을 뻗는 길을 모두 막고 "무엇을 하려 했는지"만 적는다. 쓰는 사람의 복사판, 화면, 소리, 다른 앱, 허용 창에 닿지 않는다.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <objc/runtime.h>

extern void press_start(void);
extern void press_note(NSString *what);
extern bool press_menu(NSMenu *menu);

static void turn(Class type, SEL name, BOOL ofClass, id block) {
    if (!type) return;
    Method method = ofClass ? class_getClassMethod(type, name) : class_getInstanceMethod(type, name);
    if (method) class_replaceMethod(ofClass ? object_getClass(type) : type, name, imp_implementationWithBlock(block), method_getTypeEncoding(method));
}

static NSError *refused(void) { return [NSError errorWithDomain:@"press" code:1 userInfo:nil]; }
static NSString *names(NSArray<NSURL *> *urls) { return [[urls valueForKey:@"absoluteString"] componentsJoinedByString:@" "]; }

static void shutOthers(void) {
    Class space = NSWorkspace.class;
    turn(space, @selector(openURL:), NO, ^BOOL(id me, NSURL *url) { press_note([@"열기 " stringByAppendingString:url.absoluteString ?: @""]); return YES; });
    turn(space, @selector(openURL:configuration:completionHandler:), NO, ^(id me, NSURL *url, id how, void (^done)(id, NSError *)) {
        press_note([@"열기 " stringByAppendingString:url.absoluteString ?: @""]);
        if (done) done(nil, nil);
    });
    turn(space, @selector(openURLs:withApplicationAtURL:configuration:completionHandler:), NO, ^(id me, NSArray *urls, NSURL *app, id how, void (^done)(id, NSError *)) {
        press_note([NSString stringWithFormat:@"%@ 로 열기 %@", app.lastPathComponent, names(urls)]);
        if (done) done(nil, nil);
    });
    turn(space, @selector(openApplicationAtURL:configuration:completionHandler:), NO, ^(id me, NSURL *app, id how, void (^done)(id, NSError *)) {
        press_note([@"앱 열기 " stringByAppendingString:app.lastPathComponent ?: @""]);
        if (done) done(nil, nil);
    });
    turn(space, @selector(activateFileViewerSelectingURLs:), NO, ^(id me, NSArray *urls) { press_note([@"Finder 에서 보기 " stringByAppendingString:names(urls)]); });
    turn(space, @selector(selectFile:inFileViewerRootedAtPath:), NO, ^BOOL(id me, NSString *file, NSString *root) {
        press_note([@"Finder 에서 보기 " stringByAppendingString:file ?: root]);
        return YES;
    });
    turn(space, @selector(recycleURLs:completionHandler:), NO, ^(id me, NSArray *urls, void (^done)(id, NSError *)) {
        press_note([@"휴지통에 넣기 " stringByAppendingString:names(urls)]);
        if (done) done(@{}, refused());
    });
    turn(NSApplication.class, @selector(terminate:), NO, ^(id me, id from) { press_note(@"앱 끄기"); });
    turn(NSApplication.class, @selector(hide:), NO, ^(id me, id from) { press_note(@"앱 숨기기"); });
    turn(NSApplication.class, @selector(activateIgnoringOtherApps:), NO, ^(id me, BOOL force) {});
    turn(NSApplication.class, @selector(activate), NO, ^(id me) {});
    turn(NSApplication.class, @selector(requestUserAttention:), NO, ^NSInteger(id me, NSInteger how) { press_note(@"독에서 튀어 알리기"); return 0; });
}

static void shutPanels(void) {
    void (^told)(NSSavePanel *) = ^(NSSavePanel *panel) { press_note([panel isKindOfClass:NSOpenPanel.class] ? @"파일 고르는 창" : @"저장할 곳 고르는 창"); };
    for (Class type in @[NSSavePanel.class, NSOpenPanel.class]) {
        turn(type, @selector(runModal), NO, ^NSModalResponse(NSSavePanel *me) { told(me); return NSModalResponseCancel; });
        turn(type, @selector(beginWithCompletionHandler:), NO, ^(NSSavePanel *me, void (^done)(NSModalResponse)) { told(me); done(NSModalResponseCancel); });
        turn(type, @selector(beginSheetModalForWindow:completionHandler:), NO, ^(NSSavePanel *me, NSWindow *w, void (^done)(NSModalResponse)) {
            told(me);
            done(NSModalResponseCancel);
        });
    }
    void (^asked)(NSAlert *) = ^(NSAlert *alert) {
        press_note([NSString stringWithFormat:@"묻는 창 %@ [%@]", alert.messageText, [[alert.buttons valueForKey:@"title"] componentsJoinedByString:@", "]]);
    };
    turn(NSAlert.class, @selector(runModal), NO, ^NSModalResponse(NSAlert *me) { asked(me); return NSAlertSecondButtonReturn; });
    turn(NSAlert.class, @selector(beginSheetModalForWindow:completionHandler:), NO, ^(NSAlert *me, NSWindow *w, void (^done)(NSModalResponse)) {
        asked(me);
        if (done) done(NSAlertSecondButtonReturn);
    });
    // 시스템의 메뉴는 쓰는 사람의 화면에 뜬다. 띄우지 않고 무엇이 들었는지만 넘긴다
    turn(NSClassFromString(@"NSCocoaMenuImpl"), NSSelectorFromString(@"_popUpContextMenu:context:event:forView:withFont:async:completionBlock:"), NO,
         ^(id me, NSMenu *menu, id context, id event, id view, id font, BOOL async, id done) { press_menu(menu); });
    turn(object_getClass(NSClassFromString(@"NSContextMenuImpl")), NSSelectorFromString(@"presentPopup:fromView:withContext:animated:async:completionBlock:"), NO,
         ^(id me, id popup, id view, id context, BOOL animated, BOOL async, id done) {
        // 단추 모양을 입힌 메뉴는 위의 길을 거치지 않고 이리로 온다
        NSMenu *menu = [popup respondsToSelector:@selector(menu)] ? [popup valueForKey:@"menu"] : nil;
        if ([menu isKindOfClass:NSMenu.class]) { press_menu(menu); return; }
        // 어느 메뉴인지 모르면 띄우지는 않되 놓쳤다고 말한다
        press_note([@"메뉴를 띄우려 함 " stringByAppendingString:[popup className] ?: @""]);
    });
    turn(NSMenu.class, @selector(popUpMenuPositioningItem:atLocation:inView:), NO, ^BOOL(NSMenu *me, NSMenuItem *item, NSPoint at, NSView *view) { return press_menu(me); });
}

/// 새로 뜨는 창(작은 창, 판, 풀이말)도 배경 그림 뒤에만 뜬다.
static void sinkWindows(void) {
    static IMP order;
    SEL name = @selector(orderWindow:relativeTo:);
    Method method = class_getInstanceMethod(NSWindow.class, name);
    order = method_getImplementation(method);
    method_setImplementation(method, imp_implementationWithBlock(^(NSWindow *me, NSWindowOrderingMode mode, NSInteger other) {
        NSInteger deep = CGWindowLevelForKey(kCGMinimumWindowLevelKey) + 1;
        if (mode != NSWindowOut && me.level != deep) me.level = deep;
        if (mode != NSWindowOut) me.ignoresMouseEvents = YES;
        ((void (*)(id, SEL, NSWindowOrderingMode, NSInteger))order)(me, name, mode, other);
    }));
}

/// 앞에 나서지 않는 앱에서 첫 누름은 창을 부르는 데 쓰이고 버려진다. 쓰고 있는 앱처럼 첫 누름부터 듣게 한다.
static void listenAtOnce(void) {
    turn(NSApplication.class, @selector(isActive), NO, ^BOOL(id me) { return YES; });
    unsigned count = 0;
    Class *all = objc_copyClassList(&count);
    for (unsigned i = 0; i < count; i++) {
        BOOL isView = NO;
        for (Class type = all[i]; type; type = class_getSuperclass(type)) isView |= type == NSView.class;
        if (!isView) continue;
        unsigned own = 0;
        Method *methods = class_copyMethodList(all[i], &own);
        for (unsigned j = 0; j < own; j++) {
            if (method_getName(methods[j]) == @selector(acceptsFirstMouse:)) method_setImplementation(methods[j], imp_implementationWithBlock(^BOOL(id me, NSEvent *event) { return YES; }));
        }
        free(methods);
    }
    free(all);
}

static void shutSystem(void) {
    static NSPasteboard *board;
    board = [NSPasteboard pasteboardWithUniqueName];
    turn(NSPasteboard.class, @selector(generalPasteboard), YES, ^NSPasteboard *(id me) { return board; });
    turn(NSSound.class, @selector(play), NO, ^BOOL(id me) { press_note(@"소리"); return YES; });
    turn(NSClassFromString(@"AVAudioEngine"), NSSelectorFromString(@"startAndReturnError:"), NO, ^BOOL(id me, NSError **why) {
        if (why) *why = refused();
        return NO;
    });
    Class login = NSClassFromString(@"SMAppService");
    turn(login, NSSelectorFromString(@"registerAndReturnError:"), NO, ^BOOL(id me, NSError **why) { press_note(@"로그인할 때 켜지게 올리기"); return YES; });
    turn(login, NSSelectorFromString(@"unregisterAndReturnError:"), NO, ^BOOL(id me, NSError **why) { press_note(@"로그인할 때 켜지지 않게 내리기"); return YES; });
    turn(login, NSSelectorFromString(@"openSystemSettingsLoginItems"), YES, ^(id me) { press_note(@"시스템 설정 열기(로그인 항목)"); });
    Class bell = NSClassFromString(@"UNUserNotificationCenter");
    turn(bell, NSSelectorFromString(@"requestAuthorizationWithOptions:completionHandler:"), NO, ^(id me, NSUInteger what, void (^done)(BOOL, NSError *)) {
        press_note(@"알림 허용 묻기");
        if (done) done(YES, nil);
    });
    turn(bell, NSSelectorFromString(@"addNotificationRequest:withCompletionHandler:"), NO, ^(id me, id what, void (^done)(NSError *)) {
        press_note(@"알림 띄우기");
        if (done) done(nil);
    });
    turn(NSClassFromString(@"AVCaptureDevice"), NSSelectorFromString(@"requestAccessForMediaType:completionHandler:"), YES, ^(id me, NSString *kind, void (^done)(BOOL)) {
        press_note([@"마이크·카메라 허용 묻기 " stringByAppendingString:kind]);
        if (done) done(NO);
    });
    turn(NSClassFromString(@"SFSpeechRecognizer"), NSSelectorFromString(@"requestAuthorization:"), YES, ^(id me, void (^done)(NSInteger)) {
        press_note(@"말 받아쓰기 허용 묻기");
        if (done) done(1);
    });
    turn(NSClassFromString(@"LAContext"), NSSelectorFromString(@"evaluatePolicy:localizedReason:reply:"), NO, ^(id me, NSInteger policy, NSString *why, void (^done)(BOOL, NSError *)) {
        // 그대로 두면 암호를 묻는 창이 쓰는 이의 화면 한가운데에 뜬다.
        press_note(@"본인 확인");
        if (done) done(YES, nil);
    });
    turn(NSClassFromString(@"NSConcreteTask"), NSSelectorFromString(@"launchAndReturnError:"), NO, ^BOOL(NSTask *me, NSError **why) {
        press_note([NSString stringWithFormat:@"프로그램 켜기 %@ %@", me.executableURL.lastPathComponent, [me.arguments componentsJoinedByString:@" "]]);
        if (why) *why = refused();
        return NO;
    });
}

// 허용 창을 띄우는 함수들
#define INSTEAD(new, old) \
    __attribute__((used)) static struct { const void *a; const void *b; } instead_##old __attribute__((section("__DATA,__interpose"))) = { (const void *)&new, (const void *)&old };

static Boolean trusted(CFDictionaryRef how) { press_note(@"손쉬운 사용 허용 묻기"); return AXIsProcessTrusted(); }
INSTEAD(trusted, AXIsProcessTrustedWithOptions)
static bool screenAllowed(void) { press_note(@"화면 기록 허용 묻기"); return false; }
INSTEAD(screenAllowed, CGRequestScreenCaptureAccess)

__attribute__((constructor)) static void begin(void) {
    if (!getenv("PRESS_PORT")) return;
    @autoreleasepool {
        // 켜는 자식에게까지 끼워지지 않게
        unsetenv("DYLD_INSERT_LIBRARIES");
        shutOthers();
        shutPanels();
        sinkWindows();
        listenAtOnce();
        shutSystem();
        dispatch_async(dispatch_get_main_queue(), ^{ press_start(); });
    }
}
