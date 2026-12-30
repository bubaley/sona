#import <ApplicationServices/ApplicationServices.h>
// Never touch the host's privacy settings, even when testing a missing grant.
static bool canPost = false;
static int prompts = 0;
static bool requestPost(void) { ++prompts; return canPost; }
#define CGPreflightPostEventAccess() canPost
#define CGRequestPostEventAccess() requestPost()
#import "../native/macos.m"
// Tests use a unique pasteboard. Capture the paste request without generating system events.
#include <assert.h>
static int sends=0;
static bool race=false;
static NSPasteboard *testBoard;
static bool testPaste(void) {
    ++sends;
    assert([[testBoard stringForType:NSPasteboardTypeString] isEqual:@"Тест ввода"]);
    if (race) {
        [testBoard clearContents];
        [testBoard setString:@"other copy" forType:NSPasteboardTypeString];
    }
    return true;
}
int main(){
 @autoreleasepool {
   assert(!sona_access(false) && prompts == 0);
   assert(!sona_access(true) && prompts == 1);
   canPost = true;
   assert(sona_access(false) && sona_access(true) && prompts == 1);
   canPost = false;
   assert(!sona_access(false) && prompts == 1);
   NSPasteboard *pb=[NSPasteboard pasteboardWithUniqueName];
   testBoard=pb;
   assert(pb && ![pb.name isEqual:NSPasteboardNameGeneral]);
   NSString *text=@"Тест ввода";
   assert(pasteText(pb,text,false,true,testPaste)==1);
   assert(!pb.pasteboardItems.count);
   [pb clearContents];
   NSPasteboardItem *first=[NSPasteboardItem new], *second=[NSPasteboardItem new];
   [first setString:@"Привет" forType:NSPasteboardTypeString];
   [first setString:@"<i>Привет</i>" forType:NSPasteboardTypeHTML];
   [second setString:@"file:///tmp/fixture" forType:NSPasteboardTypeFileURL];
   assert(([pb writeObjects:@[first,second]]));
   assert(pasteText(pb,text,false,true,testPaste)==1);
   assert(pb.pasteboardItems.count==2);
   assert([[pb.pasteboardItems[0] stringForType:NSPasteboardTypeString] isEqual:@"Привет"]);
   assert([[pb.pasteboardItems[0] stringForType:NSPasteboardTypeHTML] isEqual:@"<i>Привет</i>"]);
   assert([[pb.pasteboardItems[1] stringForType:NSPasteboardTypeFileURL] isEqual:@"file:///tmp/fixture"]);
   assert(pasteText(pb,text,false,false,testPaste)==0);
   assert(sends==2);
   race=true;
   assert(pasteText(pb,text,false,true,testPaste)==1);
   assert([[pb stringForType:NSPasteboardTypeString] isEqual:@"other copy"]);
   race=false;
   assert(pasteText(pb,text,true,true,testPaste)==3);
   assert([[pb stringForType:NSPasteboardTypeString] isEqual:text]);
   assert(sends==4);
   [pb releaseGlobally];
   puts("Private NSPasteboard OK: empty, multiple items, text + HTML, file URL, denied, concurrent copy, keep");
 }
}
