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

bool sona_paste(int pid) {
    if (pid <= 0 || !AXIsProcessTrusted() || pid != sona_target()) return false;
    CGEventRef down = CGEventCreateKeyboardEvent(NULL, 9, true);
    CGEventRef up = CGEventCreateKeyboardEvent(NULL, 9, false);
    if (down && up) {
        CGEventSetFlags(down, kCGEventFlagMaskCommand);
        CGEventSetFlags(up, kCGEventFlagMaskCommand);
        CGEventPostToPid(pid,down);
        CGEventPostToPid(pid,up);
    }
    if (down) CFRelease(down);
    if (up) CFRelease(up);
    return down && up;
}

void sona_present(void *ptr) {
    NSWindow *win = (__bridge NSWindow *)ptr;
    win.level = NSStatusWindowLevel;
    win.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorFullScreenAuxiliary | NSWindowCollectionBehaviorIgnoresCycle;
    win.ignoresMouseEvents = YES;
    [win orderFrontRegardless];
}
