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
    if (prompt && !AXIsProcessTrusted()) {
        NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES};
        return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
    }
    return AXIsProcessTrusted();
}

int sona_target(void) {
    @autoreleasepool {
        pid_t pid = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
        return pid == getpid() ? 0 : pid;
    }
}

int sona_mic_state(void) {
    return (int)[AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
}

void sona_open_privacy(bool mic) {
    NSString *pane = mic ? @"Privacy_Microphone" : @"Privacy_Accessibility";
    NSString *link = [@"x-apple.systempreferences:com.apple.preference.security?" stringByAppendingString:pane];
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:link]];
}

// Keep only the identity of the focused element during dictation.
static AXUIElementRef focused(pid_t pid) {
    if (pid <= 0 || !AXIsProcessTrusted()) return NULL;
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    AXUIElementSetMessagingTimeout(app, 0.12);
    CFTypeRef value = NULL;
    AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute, &value);
    CFRelease(app);
    if (!value) return NULL;
    if (CFGetTypeID(value) != AXUIElementGetTypeID()) {
        CFRelease(value);
        return NULL;
    }
    AXUIElementSetMessagingTimeout((AXUIElementRef)value, 0.2);
    return (AXUIElementRef)value;
}

uintptr_t sona_focused(int pid) { return (uintptr_t)focused(pid); }
void sona_release(uintptr_t element) { if (element) CFRelease((CFTypeRef)element); }

static id attribute(AXUIElementRef element, CFStringRef name) {
    CFTypeRef value = NULL;
    AXUIElementCopyAttributeValue(element, name, &value);
    return CFBridgingRelease(value);
}

static bool selection(AXUIElementRef element, CFRange *range) {
    id val = attribute(element, kAXSelectedTextRangeAttribute);
    return val && CFGetTypeID((__bridge CFTypeRef)val) == AXValueGetTypeID() &&
        AXValueGetValue((__bridge AXValueRef)val, kAXValueCFRangeType, range) && range->location >= 0;
}

// Verify just the inserted UTF-16 range and the new caret. Never read or persist
// the full contents of a form. A successful event post alone proves nothing.
static bool matches(AXUIElementRef element, CFIndex start, NSString *text) {
    CFRange range = CFRangeMake(start, (CFIndex)text.length);
    CFRange caret;
    if (!selection(element, &caret) || caret.location != start + range.length || caret.length) return false;
    AXValueRef query = AXValueCreate(kAXValueCFRangeType, &range);
    if (!query) return false;
    CFTypeRef value = NULL;
    AXUIElementCopyParameterizedAttributeValue(element, kAXStringForRangeParameterizedAttribute, query, &value);
    CFRelease(query);
    id inserted = CFBridgingRelease(value);
    return [inserted isEqual:text];
}

static bool sona_type_text(pid_t pid, NSString *text) {
    // Editors with read-only AXSelectedText may accept Unicode keyboard events.
    // Avoid synthetic modifiers and never stage the transcript in NSPasteboard.
    CGEventRef down = CGEventCreateKeyboardEvent(NULL, 0, true);
    CGEventRef up = CGEventCreateKeyboardEvent(NULL, 0, false);
    bool sent = false;
    if (down && up) {
        CGEventSetFlags(down, 0);
        CGEventSetFlags(up, 0);
        for (NSUInteger pos = 0; pos < text.length && pid == sona_target();) {
            unichar buf[20];
            NSUInteger n = MIN(20, text.length - pos);
            if (CFStringIsSurrogateHighCharacter([text characterAtIndex:pos+n-1])) --n;
            if (!n) break;
            [text getCharacters:buf range:NSMakeRange(pos, n)];
            CGEventKeyboardSetUnicodeString(down, n, buf);
            CGEventKeyboardSetUnicodeString(up, n, buf);
            CGEventPostToPid(pid, down);
            CGEventPostToPid(pid, up);
            sent = true;
            pos += n;
        }
    }
    if (down) CFRelease(down);
    if (up) CFRelease(up);
    return sent;
}

// 0 = unavailable, 1 = sent but unverified, 2 = confirmed.
int sona_insert(int pid, uintptr_t original, const uint8_t *bytes, size_t length) {
    @autoreleasepool {
        if (pid <= 0 || !AXIsProcessTrusted() || pid != sona_target()) return 0;
        NSString *text = [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding];
        if (!text.length) return 0;
        __attribute__((objc_precise_lifetime)) id current = CFBridgingRelease(focused(pid));
        AXUIElementRef field = (__bridge AXUIElementRef)current;
        if (!field || !original || !CFEqual(field, (AXUIElementRef)original)) return 0;
        if ([attribute(field, kAXSubroleAttribute) isEqual:(__bridge NSString *)kAXSecureTextFieldSubrole]) return 0;
        CFRange before;
        bool rangeKnown = selection(field, &before);
        Boolean writable = false;
        AXUIElementIsAttributeSettable(field, kAXSelectedTextAttribute, &writable);
        if (pid != sona_target()) return 0;
        if (writable) {
            AXError error = AXUIElementSetAttributeValue(field, kAXSelectedTextAttribute, (__bridge CFStringRef)text);
            // Never send twice on a timeout. The editor may still be processing the first request.
            if (error != kAXErrorSuccess && error != kAXErrorCannotComplete) return 0;
        } else {
            id role = attribute(field, kAXRoleAttribute);
            if (!rangeKnown && ![role isEqual:@"AXTextArea"] && ![role isEqual:@"AXTextField"] &&
                ![role isEqual:@"AXComboBox"] && ![role isEqual:@"AXWebArea"]) return 0;
            if (!sona_type_text(pid, text)) return 0;
        }
        if (rangeKnown) {
            for (int i = 0; i < 3; i++) {
                [NSThread sleepForTimeInterval:0.045];
                if (matches(field, before.location, text)) return 2;
            }
        }
        return 1;
    }
}

void sona_present(void *ptr) {
    NSWindow *win = (__bridge NSWindow *)ptr;
    win.level = NSStatusWindowLevel;
    win.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorFullScreenAuxiliary | NSWindowCollectionBehaviorIgnoresCycle;
    win.ignoresMouseEvents = YES;
    [win orderFrontRegardless];
}
