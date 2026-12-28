#import <CoreText/CoreText.h>
#import <UIKit/UIKit.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

extern void azs_ios_main(const char *documents);

// Bevy's non-send clipboard resource runs on winit's main thread. Only an
// explicit paste action touches UIPasteboard.string (which can ask permission).
char *azs_paste(void) {
    @autoreleasepool {
        const char *value = UIPasteboard.generalPasteboard.string.UTF8String;
        return value ? strdup(value) : NULL;
    }
}

bool azs_copy(const char *value) {
    @autoreleasepool {
        NSString *text = [NSString stringWithUTF8String:value];
        if (!text) return false;
        UIPasteboard.generalPasteboard.string = text;
        return true;
    }
}

// Only used if verification returns before winit creates UIApplication.
// Never attempt to start a second event loop from applicationDidBecomeActive.
@interface InstallGuide : UIResponder <UIApplicationDelegate>
@property(nonatomic, strong) UIWindow *window;
@end

@implementation InstallGuide
- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
    UIViewController *controller = [UIViewController new];
    controller.view.backgroundColor = [UIColor colorWithRed:0.09 green:0.05 blue:0.03 alpha:1];
    UILabel *guide = [UILabel new];
    guide.textColor = [UIColor colorWithRed:1 green:0.87 blue:0.60 alpha:1];
    guide.textAlignment = NSTextAlignmentCenter;
    guide.numberOfLines = 0;
    guide.font = [UIFont preferredFontForTextStyle:UIFontTextStyleHeadline];
    guide.adjustsFontSizeToFitWidth = YES;
    guide.minimumScaleFactor = 0.65;
    guide.text = @"Azeroth Survivors\n\n未找到完整的 WoW 1.12.1（5875）数据。\n"
                  "请在「文件」→「我的 iPhone / iPad」→「Azeroth Survivors」中放入整个 Data 文件夹。\n"
                  "确认 MPQ 已下载到本机，然后从应用切换器关闭并重新打开游戏。\n\n"
                  "Copy Data into Files → On My iPhone / iPad → Azeroth Survivors, then close and relaunch.";
    guide.translatesAutoresizingMaskIntoConstraints = NO;
    [controller.view addSubview:guide];
    UILayoutGuide *area = controller.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [guide.centerXAnchor constraintEqualToAnchor:area.centerXAnchor],
        [guide.centerYAnchor constraintEqualToAnchor:area.centerYAnchor],
        [guide.widthAnchor constraintEqualToAnchor:area.widthAnchor multiplier:0.90],
        [guide.heightAnchor constraintLessThanOrEqualToAnchor:area.heightAnchor multiplier:0.95]
    ]];
    self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
    self.window.rootViewController = controller;
    [self.window makeKeyAndVisible];
    return YES;
}
@end

int main(int argc, char **argv) {
    @autoreleasepool {
        NSFileManager *files = NSFileManager.defaultManager;
        NSURL *documents = [files URLForDirectory:NSDocumentDirectory inDomain:NSUserDomainMask
                                 appropriateForURL:nil create:YES error:nil];
        NSURL *cache = [files URLForDirectory:NSCachesDirectory inDomain:NSUserDomainMask
                            appropriateForURL:nil create:YES error:nil];
        if (cache) setenv("AZS_CACHE_DIR", cache.fileSystemRepresentation, 1);
        // CoreText locates the installed font even when iOS changes its path.
        CTFontRef font = CTFontCreateWithName(CFSTR("PingFangSC-Regular"), 16, NULL);
        if (font) {
            NSURL *url = CFBridgingRelease(CTFontCopyAttribute(font, kCTFontURLAttribute));
            if (url.isFileURL) setenv("AZS_SYSTEM_FONT", url.fileSystemRepresentation, 1);
            CFRelease(font);
        }
        if (documents) azs_ios_main(documents.fileSystemRepresentation);
        return UIApplicationMain(argc, argv, nil, NSStringFromClass(InstallGuide.class));
    }
}
