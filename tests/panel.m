#import "../native/macos.m"
#import <WebKit/WebKit.h>
#include <assert.h>

// Match Wry's acceptFirstMouse setting for the recording webview.
@interface FirstMouseWebView : WKWebView
@end
@implementation FirstMouseWebView
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
@end

static void pump(void) {
    [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:.01]];
}

static id js(WKWebView *view, NSString *expr) {
    __block BOOL done = NO;
    __block id value;
    [view evaluateJavaScript:expr completionHandler:^(id result, NSError *error) {
        if (error) NSLog(@"%@",error);
        done = YES;
        value = result;
    }];
    for (int i=0; i<500 && !done; ++i) pump();
    assert(done);
    return value;
}

static WKWebView *loadIndicator(NSWindow *host) {
    WKWebViewConfiguration *config = [WKWebViewConfiguration new];
    config.websiteDataStore = [WKWebsiteDataStore nonPersistentDataStore];
    NSString *mock = @"window.result=[];window.__TAURI__={event:{listen:async()=>{}},core:{invoke:async(cmd,args)=>{"
        "if(cmd==='snapshot')return {settings:{interface:'ru'},layout:{epoch:13,edge:'bottom',actions:'always'},status:{phase:'recording'}};"
        "if(cmd==='stop_dictation')result.push(args.action);if(cmd==='mounted')window.ready=true;}}};";
    [config.userContentController addUserScript:[[WKUserScript alloc] initWithSource:mock
        injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    WKWebView *web = [[FirstMouseWebView alloc] initWithFrame:host.contentView.bounds configuration:config];
    [host.contentView addSubview:web];
    NSURL *url = [NSURL fileURLWithPath:@"ui/hud.html"];
    [web loadFileURL:url allowingReadAccessToURL:url.URLByDeletingLastPathComponent];
    for (int i=0; i<1000 && web.loading; ++i) pump();
    for (int i=0; i<100 && ![js(web,@"window.ready") boolValue]; ++i) pump();
    assert([js(web,@"window.ready") boolValue]);
    return web;
}

static void clickAction(WKWebView *web, NSString *action) {
    NSString *loc = [NSString stringWithFormat:
        @"(()=>{const b=document.querySelector('[data-action=%@]').getBoundingClientRect();return [b.x+b.width/2,b.y+b.height/2]})()",action];
    NSArray *point=js(web,loc);
    assert(point.count==2);
    NSPoint location=NSMakePoint([point[0] doubleValue],140-[point[1] doubleValue]);
    // Send local events only to this invisible fixture, never to the OS.
    hudPanel.ignoresMouseEvents = NO;
    for (int type=NSEventTypeLeftMouseDown; type<=NSEventTypeLeftMouseUp; ++type) {
        NSEvent *event=[NSEvent mouseEventWithType:type location:location modifierFlags:0
            timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:hudPanel.windowNumber
            context:nil eventNumber:type clickCount:1 pressure:1.0];
        [hudPanel sendEvent:event];
        pump();
    }
    for (int i=0; i<200 && ![js(web,@"result[result.length-1]") isEqual:action]; ++i) pump();
    assert([js(web,@"result[result.length-1]") isEqual:action]);
}

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        [NSApp finishLaunching];
        NSWindow *host = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,360,140)
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        WKWebView *web = loadIndicator(host);
        preparePanel(host);
        assert([hudPanel isKindOfClass:NSPanel.class]);
        assert(hudPanel.styleMask & NSWindowStyleMaskNonactivatingPanel);
        assert(!hudPanel.canBecomeKeyWindow && !hudPanel.canBecomeMainWindow);
        assert(!hudPanel.hidesOnDeactivate && hudPanel.ignoresMouseEvents);
        assert(web.window == hudPanel && !hudPanel.visible);
        sona_hud_bounds(80, 6, 200, 38);
        assert(hudPanel.hitTimer.valid);
        sona_hide_hud();
        assert(!hudPanel.hitTimer && hudPanel.ignoresMouseEvents);
        // AppKit dispatches window events only to ordered windows.
        hudPanel.alphaValue=0;
        [host setFrameOrigin:NSMakePoint(-80000,-80000)];
        sona_present((__bridge void *)host);
        assert(web.window == hudPanel && NSEqualRects(host.frame, hudPanel.frame));
        for (NSString *action in @[@"history", @"copy", @"insert"]) {
            clickAction(web,action);
            assert(!host.visible && !hudPanel.keyWindow && !hudPanel.mainWindow);
        }
        assert([js(web,@"result.join(',')") isEqual:@"history,copy,insert"]);
        sona_hide_hud();
        puts("Nonactivating recording panel OK: history, copy, insert");
    }
}
