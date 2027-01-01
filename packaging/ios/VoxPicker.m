#import <UIKit/UIKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

// The callback consumes the borrowed strings before it returns. No URL
// or security-scoped resource is retained by the editor.
typedef void (*VoxResult)(const char *name, const char *path, const char *error);

@interface FroxelPicker : NSObject <UIDocumentPickerDelegate, UIAdaptivePresentationControllerDelegate>
@property(nonatomic) VoxResult reply;
@end

// UIKit keeps a weak delegate. All access to active is on the main queue.
static FroxelPicker *active;

@implementation FroxelPicker
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)picker {
    if (active != self) return;
    VoxResult reply = self.reply;
    active = nil;
    reply(NULL, NULL, NULL);
}

- (void)presentationControllerDidDismiss:(UIPresentationController *)controller {
    [self documentPickerWasCancelled:(UIDocumentPickerViewController *)controller.presentedViewController];
}

- (void)documentPicker:(UIDocumentPickerViewController *)picker didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    if (active != self) return;
    VoxResult reply = self.reply;
    active = nil;
    NSURL *url = urls.firstObject;
    if (!url || [url.pathExtension caseInsensitiveCompare:@"vox"] != NSOrderedSame) {
        reply(NULL, NULL, "Select a .vox file.");
        return;
    }
    // Import mode gives us a temporary copy, including for iCloud providers.
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        reply(url.lastPathComponent.UTF8String, url.fileSystemRepresentation, NULL);
    });
}
@end

void froxel_pick_vox(VoxResult reply) {
    dispatch_async(dispatch_get_main_queue(), ^{
        UIViewController *root = nil;
        for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
            if (scene.activationState != UISceneActivationStateForegroundActive ||
                ![scene isKindOfClass:UIWindowScene.class]) continue;
            for (UIWindow *window in ((UIWindowScene *)scene).windows) {
                if (window.isKeyWindow) root = window.rootViewController;
            }
            if (root) break;
        }
        if (!root || root.presentedViewController || active) {
            reply(NULL, NULL, "Files is unavailable.");
            return;
        }
        // Providers can report an unknown extension as generic data.
        UIDocumentPickerViewController *picker = [[UIDocumentPickerViewController alloc]
            initForOpeningContentTypes:@[UTTypeData] asCopy:YES];
        active = [FroxelPicker new];
        active.reply = reply;
        picker.delegate = active;
        picker.presentationController.delegate = active;
        [root presentViewController:picker animated:YES completion:nil];
    });
}

#define EVENT_STANDALONE 1
#import "EventLinks.m"

// Called on the UI thread. Never accept a document path from an event link.
int froxel_island_workshop(void) {
    NSString *link = @"lonje-froxel://event/island-workshop";
    NSTimeInterval now = NSDate.date.timeIntervalSince1970;
    for (NSDictionary *e in effectiveEvents()) {
        if (![e[@"url"] isEqual:link] || now < [e[@"start"] doubleValue] || now >= [e[@"end"] doubleValue]) continue;
        NSData *data = [NSData dataWithContentsOfFile:mailbox()];
        if (data) {
            [NSFileManager.defaultManager removeItemAtPath:mailbox() error:nil];
            NSDictionary *record = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
            if ([record isKindOfClass:NSDictionary.class] && [record[@"url"] isEqual:link]) return 2;
        }
        return 1;
    }
    return 0;
}

// UIKit delivers scene URLs to the scene delegate, including on cold launch.
// Keep winit's window attachment and forward both URL entry points to EventLinks.
@interface WorkshopSceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) id<UIWindowSceneDelegate> windows;
@end
@implementation WorkshopSceneDelegate
- (void)scene:(UIScene *)scene willConnectToSession:(UISceneSession *)session
      options:(UISceneConnectionOptions *)options {
    self.windows = [NSClassFromString(@"WinitSceneDelegate") new];
    [self.windows scene:scene willConnectToSession:session options:options];
    [self scene:scene openURLContexts:options.URLContexts];
}
- (void)scene:(UIScene *)scene openURLContexts:(NSSet<UIOpenURLContext *> *)contexts {
    for (UIOpenURLContext *context in contexts) if (receive(context.URL)) break;
}
@end
