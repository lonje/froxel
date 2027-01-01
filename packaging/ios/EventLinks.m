#import <UIKit/UIKit.h>
#import "EventCalendar.h"

// Only bundled events can be opened. A URL cannot change dates or select files.
@interface EventLinks : NSObject <UIApplicationDelegate, UIWindowSceneDelegate>
@end
#ifndef EVENT_STANDALONE
@interface GDTAppDelegate : NSObject
+ (void)addService:(id)service;
@end
@implementation GDTAppDelegate (EventLinks)
+ (void)load {
    [self addService:[EventLinks new]];
}
@end
#endif

@implementation EventLinks
static NSString *mailbox(void) {
    return [NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject
        stringByAppendingPathComponent:@".event-link"];
}

static NSArray *effectiveEvents(void) {
#if TARGET_OS_SIMULATOR
    // The simulator harness may move the time window of an existing route only.
    NSString *path = [mailbox().stringByDeletingLastPathComponent stringByAppendingPathComponent:@".event-preview"];
    NSString *url = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
    if (url.length) {
        for (NSDictionary *entry in eventCalendar()) {
            if ([entry[@"url"] isEqual:url]) {
                NSTimeInterval now = NSDate.date.timeIntervalSince1970;
                return @[@{@"url":url, @"start":@(now-60), @"end":@(now+3600)}];
            }
        }
    }
#endif
    return eventCalendar();
}

static void publishCalendar(void) {
    NSString *path = [mailbox().stringByDeletingLastPathComponent stringByAppendingPathComponent:@".event-calendar"];
    NSData *json = [NSJSONSerialization dataWithJSONObject:effectiveEvents() options:0 error:nil];
    if (![json writeToFile:path atomically:YES])
        [NSFileManager.defaultManager removeItemAtPath:path error:nil];
    [NSFileManager.defaultManager removeItemAtPath:mailbox() error:nil];
}

static BOOL receive(NSURL *url) {
    if (!url) return NO;
    NSTimeInterval now = NSDate.date.timeIntervalSince1970;
    for (NSDictionary *event in effectiveEvents()) {
        if (![url.absoluteString isEqual:event[@"url"]] ||
            now < [event[@"start"] doubleValue] || now >= [event[@"end"] doubleValue]) continue;
        NSData *payload = [NSJSONSerialization dataWithJSONObject:event options:0 error:nil];
        if (![payload writeToFile:mailbox() atomically:YES]) return NO;
        [NSNotificationCenter.defaultCenter postNotificationName:@"EventLinkReceived" object:event];
        return YES;
    }
    return NO;
}

#ifdef EVENT_STANDALONE
// winit starts UIApplication without a delegate.
+ (void)load {
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(launched:)
        name:UIApplicationDidFinishLaunchingNotification object:nil];
}
+ (void)launched:(NSNotification *)note {
    publishCalendar();
    static EventLinks *links;
    if (!UIApplication.sharedApplication.delegate) {
        links = [EventLinks new];
        UIApplication.sharedApplication.delegate = links;
    }
    receive(note.userInfo[UIApplicationLaunchOptionsURLKey]);
}
#else
- (BOOL)application:(UIApplication *)app didFinishLaunchingWithOptions:(NSDictionary *)options {
    publishCalendar();
    receive(options[UIApplicationLaunchOptionsURLKey]);
    return YES;
}
#endif
- (BOOL)application:(UIApplication *)app openURL:(NSURL *)url options:(NSDictionary *)options {
    return receive(url);
}
- (void)scene:(UIScene *)scene openURLContexts:(NSSet<UIOpenURLContext *> *)contexts API_AVAILABLE(ios(13.0)) {
    for (UIOpenURLContext *context in contexts) if (receive(context.URL)) break;
}
- (void)scene:(UIScene *)scene willConnectToSession:(UISceneSession *)session
      options:(UISceneConnectionOptions *)options API_AVAILABLE(ios(13.0)) {
    [self scene:scene openURLContexts:options.URLContexts];
}
@end

#ifndef EVENT_STANDALONE
void event_links_init(void) {}
void event_links_deinit(void) {}
#endif
