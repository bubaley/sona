#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <ApplicationServices/ApplicationServices.h>

// Called on the recording worker. Never wait for the user on the main queue.
bool sona_mic(void) {
    @autoreleasepool {
        AVAuthorizationStatus state = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
        if (state != AVAuthorizationStatusNotDetermined) return state == AVAuthorizationStatusAuthorized;
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block BOOL granted = NO;
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL ok) {
            granted = ok;
            dispatch_semaphore_signal(done);
        }];
        if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 90 * NSEC_PER_SEC))) return false;
        return granted;
    }
}

bool sona_access(bool prompt) {
    // Test the permission CGEventPost actually needs. Only an explicit user
    // action may request access, never a status refresh or a paste attempt.
    return CGPreflightPostEventAccess() || (prompt && CGRequestPostEventAccess());
}

int sona_mic_state(void) {
    return (int)[AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
}

void sona_open_privacy(bool mic) {
    NSString *pane = mic ? @"Privacy_Microphone" : @"Privacy_Accessibility";
    NSString *link = [@"x-apple.systempreferences:com.apple.preference.security?" stringByAppendingString:pane];
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:link]];
}

// Some editors expose no editable accessibility element. Post the same Cmd+V
// as a physical keyboard, without reading the target field or retrying input.
static bool postPaste(void) {
    // Never send a transcript to Sona's own search field.
    if (NSRunningApplication.currentApplication.active) return false;
    CGEventRef down = CGEventCreateKeyboardEvent(NULL, 9, true);
    CGEventRef up = CGEventCreateKeyboardEvent(NULL, 9, false);
    bool ok = down && up;
    if (ok) {
        CGEventSetFlags(down, kCGEventFlagMaskCommand);
        CGEventSetFlags(up, kCGEventFlagMaskCommand);
        CGEventPost(kCGHIDEventTap, down);
        CGEventPost(kCGHIDEventTap, up);
    }
    if (down) CFRelease(down);
    if (up) CFRelease(up);
    return ok;
}

// Snapshot all representations (including rich text, images and file URLs)
// before changing ownership. Never persist clipboard contents to disk.
static NSArray<NSPasteboardItem *> *snapshotItems(NSPasteboard *board) {
    NSMutableArray *saved = [NSMutableArray array];
    for (NSPasteboardItem *item in board.pasteboardItems) {
        NSPasteboardItem *clone = [[NSPasteboardItem alloc] init];
        for (NSPasteboardType type in item.types) {
            NSData *data = [item dataForType:type];
            if (data) [clone setData:data forType:type];
        }
        if (!clone.types.count) return nil;
        [saved addObject:clone];
    }
    return saved;
}

static bool restoreItems(NSPasteboard *board, NSInteger stamp, NSArray *items) {
    if (board.changeCount != stamp) return true; // don't overwrite a newer copy
    [board clearContents];
    return !items.count || [board writeObjects:items];
}

// Result bits: posted, kept in clipboard, failed to restore.
static int pasteText(NSPasteboard *board, NSString *text, bool keep, bool allowed, bool (*sendPaste)(void)) {
    if (!text.length || (!allowed && !keep)) return 0;
    NSInteger before = board.changeCount;
    NSArray *saved = keep ? @[] : snapshotItems(board);
    if (!saved || before != board.changeCount) return 0;
    NSPasteboardItem *item = [[NSPasteboardItem alloc] init];
    if (![item setString:text forType:NSPasteboardTypeString]) return 0;
    if (!keep) [item setData:NSData.data forType:@"org.nspasteboard.TransientType"];
    NSInteger cleared = [board clearContents];
    if (![board writeObjects:@[item]]) {
        if (!keep) restoreItems(board, cleared, saved);
        return 0;
    }
    NSInteger stamp = board.changeCount;
    // Give the receiving process time to read the pasteboard. This runs on
    // the dictation worker, never on the AppKit event loop.
    [NSThread sleepForTimeInterval:0.045];
    if (board.changeCount != stamp) return 0;
    bool posted = allowed && sendPaste();
    if (keep) return (posted ? 1 : 0) | 2;
    if (posted) [NSThread sleepForTimeInterval:0.45];
    if (!restoreItems(board, stamp, saved)) return (posted ? 1 : 0) | 4;
    return posted ? 1 : 0;
}

int sona_paste(const uint8_t *bytes, size_t length, bool keep) {
    @autoreleasepool {
        NSString *text = [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding];
        return pasteText(NSPasteboard.generalPasteboard, text, keep, sona_access(false), postPaste);
    }
}

// A non-key NSWindow can still activate Sona and pull its main window in
// front of the editor. Create a real nonactivating panel from the outset.
@interface SonaRecordingPanel : NSPanel
@property(nonatomic) NSRect controls;
@property(nonatomic,strong) NSTimer *hitTimer;
@end

@implementation SonaRecordingPanel
- (BOOL)canBecomeKeyWindow { return NO; }
- (BOOL)canBecomeMainWindow { return NO; }

- (instancetype)initWithFrame:(NSRect)frame {
    self = [super initWithContentRect:frame
        styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    if (self) {
        self.level = NSStatusWindowLevel;
        self.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
            NSWindowCollectionBehaviorFullScreenAuxiliary | NSWindowCollectionBehaviorIgnoresCycle;
        self.hidesOnDeactivate = NO;
        self.becomesKeyOnlyIfNeeded = YES;
        self.releasedWhenClosed = NO;
        self.opaque = NO;
        self.backgroundColor = NSColor.clearColor;
        self.hasShadow = NO;
        self.acceptsMouseMovedEvents = YES;
        self.ignoresMouseEvents = YES;
    }
    return self;
}

// Screen coordinates in AppKit use a bottom-left origin. WebKit sends the
// measured control rect in points relative to the top left of the panel.
- (void)updateHitArea {
    NSPoint point = self.mouseLocationOutsideOfEventStream;
    point.y = NSHeight(self.frame) - point.y;
    BOOL ignore = !NSPointInRect(point, self.controls);
    if (ignore != self.ignoresMouseEvents) self.ignoresMouseEvents = ignore;
}

- (void)setControls:(NSRect)rect {
    _controls = rect;
    if (NSIsEmptyRect(rect)) {
        [self.hitTimer invalidate];
        self.hitTimer = nil;
        self.ignoresMouseEvents = YES;
        return;
    }
    [self updateHitArea];
    if (!self.hitTimer) {
        __weak SonaRecordingPanel *panel = self;
        self.hitTimer = [NSTimer scheduledTimerWithTimeInterval:1.0/40 repeats:YES
            block:^(__unused NSTimer *timer) { [panel updateHitArea]; }];
    }
}
@end

// One HUD webview for the lifetime of the app. Keep Tauri's window hidden
// and use it only as the geometry source. All access is on the main thread.
static SonaRecordingPanel *hudPanel;

static void preparePanel(NSWindow *win) {
    if (!hudPanel) {
        hudPanel = [[SonaRecordingPanel alloc] initWithFrame:win.frame];
        NSView *content = win.contentView;
        win.contentView = [[NSView alloc] initWithFrame:content.bounds];
        hudPanel.contentView = content;
    }
    [hudPanel setFrame:win.frame display:NO];
}

void sona_present(void *ptr) {
    preparePanel((__bridge NSWindow *)ptr);
    [hudPanel orderFrontRegardless];
}

void sona_hud_bounds(int x, int y, int width, int height) {
    hudPanel.controls = NSMakeRect(x,y,width,height);
}

void sona_hide_hud(void) {
    hudPanel.controls = NSZeroRect;
    [hudPanel orderOut:nil];
}

bool sona_hud_click(void) {
    return hudPanel && NSApp.currentEvent.window == hudPanel;
}
