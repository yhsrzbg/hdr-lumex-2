// SPDX-License-Identifier: GPL-3.0-or-later
// AppKit owns the main thread. Only our own C ABI crosses into Rust.
#ifndef GL_SILENCE_DEPRECATION
#define GL_SILENCE_DEPRECATION
#endif
#import <Cocoa/Cocoa.h>
#import <OpenGL/gl3.h>
#include <dlfcn.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern void rust_init(void);
extern void rust_draw(int width, int height, double scale);
extern void rust_destroy(void);
extern void rust_open(const char *path);
extern void rust_hover(int active);
extern void rust_pointer(double x, double y, int button, int down, int modifiers);
extern void rust_scroll(double x, double y, int modifiers);
extern void rust_zoom(double factor);

void *mac_gl_proc(const char *name) { return dlsym(RTLD_DEFAULT, name); }
void mac_free(char *path) { free(path); }

// A modal panel runs a nested event loop, potentially inside rust_draw.
static BOOL inPanel;
char *mac_dialog(const char *suggested) {
    if (inPanel) return NULL;
    inPanel = YES;
    NSOpenGLContext *context = NSOpenGLContext.currentContext;
    NSSavePanel *panel;
    if (suggested) {
        panel = NSSavePanel.savePanel;
        NSString *name = [NSString stringWithUTF8String:suggested];
        panel.nameFieldStringValue = name;
        // Have AppKit confirm replacement of the final, extended filename.
        panel.allowedFileTypes = @[name.pathExtension];
        panel.extensionHidden = NO;
    } else {
        NSOpenPanel *open = NSOpenPanel.openPanel;
        open.canChooseDirectories = NO;
        open.allowsMultipleSelection = NO;
        panel = open;
    }
    char *path = NULL;
    if ([panel runModal] == NSModalResponseOK && panel.URL.isFileURL) {
        const char *bytes = panel.URL.fileSystemRepresentation;
        if (bytes) path = strdup(bytes);
    }
    [context makeCurrentContext];
    inPanel = NO;
    return path;
}

static int modifiers(NSEvent *e) {
    NSEventModifierFlags f = e.modifierFlags;
    return ((f & NSEventModifierFlagShift) ? 1 : 0)
         | ((f & NSEventModifierFlagControl) ? 2 : 0)
         | ((f & NSEventModifierFlagOption) ? 4 : 0)
         | ((f & NSEventModifierFlagCommand) ? 8 : 0);
}

static NSURL *droppedFile(id<NSDraggingInfo> info) {
    return [[info.draggingPasteboard readObjectsForClasses:@[NSURL.class]
                   options:@{NSPasteboardURLReadingFileURLsOnlyKey: @YES}] firstObject];
}

@interface LumexView : NSOpenGLView <NSDraggingDestination>
@property(nonatomic, strong) NSTrackingArea *tracking;
@property(nonatomic, strong) NSURL *pendingURL;
@property(nonatomic) BOOL initialized;
@property(nonatomic) BOOL drawing;
@property(nonatomic) BOOL smoke;
@property(nonatomic) BOOL passed;
@property(nonatomic) BOOL hovering;
@property(nonatomic) NSTimeInterval firstFrame;
@property(nonatomic) NSUInteger frames;
@end

@implementation LumexView
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)available { return _initialized && !_drawing && !inPanel; }

- (void)shutdown {
    if (!_initialized) return;
    _initialized = NO;
    [self.openGLContext makeCurrentContext];
    rust_destroy();
    [NSOpenGLContext clearCurrentContext];
}

- (void)drawRect:(NSRect)dirty {
    if (_drawing || inPanel) return;
    NSRect pixels = [self convertRectToBacking:self.bounds];
    int width = (int)lround(pixels.size.width), height = (int)lround(pixels.size.height);
    if (width <= 0 || height <= 0) return;
    _drawing = YES;
    NSOpenGLContext *context = self.openGLContext;
    [context makeCurrentContext];
    if (!_initialized) {
        rust_init();
        _initialized = YES;
    }
    if (_pendingURL) {
        const char *path = _pendingURL.fileSystemRepresentation;
        if (path) rust_open(path);
        _pendingURL = nil;
    }
    rust_hover(_hovering);
    rust_draw(width, height, self.window.backingScaleFactor);
    if (_smoke && !_passed) {
        NSTimeInterval now = NSProcessInfo.processInfo.systemUptime;
        if (++_frames == 1) _firstFrame = now;
        if (now - _firstFrame >= 3.0 && _frames >= 10) {
            // Check the actual back buffer, not just the number of callbacks.
            GLubyte row[512][4] = {0};
            int n = MIN(width, 512);
            glReadPixels(0, height / 2, n, 1, GL_RGBA, GL_UNSIGNED_BYTE, row);
            for (int i = 1; i < n; ++i) {
                if (memcmp(row[0], row[i], 3) != 0) {
                    _passed = YES;
                    fprintf(stderr, "MAC_SMOKE_RENDER_OK %dx%d %lu frames\n",
                            width, height, (unsigned long)_frames);
                    break;
                }
            }
        }
    }
    [context flushBuffer];
    _drawing = NO;
}

- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (_tracking) [self removeTrackingArea:_tracking];
    _tracking = [[NSTrackingArea alloc] initWithRect:NSZeroRect
        options:NSTrackingActiveInKeyWindow | NSTrackingInVisibleRect |
                NSTrackingMouseEnteredAndExited | NSTrackingMouseMoved
        owner:self userInfo:nil];
    [self addTrackingArea:_tracking];
}

- (void)pointer:(NSEvent *)e button:(int)button down:(BOOL)down {
    if (![self available]) return;
    NSPoint p = [self convertPoint:e.locationInWindow fromView:nil];
    rust_pointer(p.x, NSMaxY(self.bounds) - p.y, button, down, modifiers(e));
    self.needsDisplay = YES;
}
- (void)mouseMoved:(NSEvent *)e { [self pointer:e button:-1 down:NO]; }
- (void)mouseEntered:(NSEvent *)e { [self mouseMoved:e]; }
- (void)mouseExited:(NSEvent *)e { [self pointer:e button:-2 down:NO]; }
- (void)mouseDragged:(NSEvent *)e { [self mouseMoved:e]; }
- (void)rightMouseDragged:(NSEvent *)e { [self mouseMoved:e]; }
- (void)otherMouseDragged:(NSEvent *)e { [self mouseMoved:e]; }
- (void)mouseDown:(NSEvent *)e { [self pointer:e button:0 down:YES]; }
- (void)mouseUp:(NSEvent *)e { [self pointer:e button:0 down:NO]; }
- (void)rightMouseDown:(NSEvent *)e { [self pointer:e button:1 down:YES]; }
- (void)rightMouseUp:(NSEvent *)e { [self pointer:e button:1 down:NO]; }
- (void)otherMouseDown:(NSEvent *)e { if (e.buttonNumber == 2) [self pointer:e button:2 down:YES]; }
- (void)otherMouseUp:(NSEvent *)e { if (e.buttonNumber == 2) [self pointer:e button:2 down:NO]; }
- (void)scrollWheel:(NSEvent *)e {
    if (![self available]) return;
    [self mouseMoved:e];
    double unit = e.hasPreciseScrollingDeltas ? 1.0 : 32.0;
    rust_scroll(unit * e.scrollingDeltaX, unit * e.scrollingDeltaY, modifiers(e));
}
- (void)magnifyWithEvent:(NSEvent *)e {
    if (![self available]) return;
    [self mouseMoved:e];
    rust_zoom(MAX(0.01, 1.0 + e.magnification));
}

- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)info {
    _hovering = !inPanel && droppedFile(info) != nil &&
        (info.draggingSourceOperationMask & NSDragOperationCopy) != 0;
    return _hovering ? NSDragOperationCopy : NSDragOperationNone;
}
- (void)draggingExited:(id<NSDraggingInfo>)info { _hovering = NO; }
- (BOOL)performDragOperation:(id<NSDraggingInfo>)info {
    _hovering = NO;
    NSURL *url = droppedFile(info);
    if (inPanel || !url) return NO;
    self.pendingURL = url;
    return YES;
}
@end

@interface LumexHost : NSObject <NSApplicationDelegate, NSWindowDelegate>
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) LumexView *view;
@property(nonatomic, strong) NSTimer *timer;
@property(nonatomic) NSTimeInterval started;
@end

static NSMenu *submenu(NSString *title) {
    NSMenu *menu = [[NSMenu alloc] initWithTitle:title];
    NSMenuItem *item = [NSApp.mainMenu addItemWithTitle:title action:NULL keyEquivalent:@""];
    item.submenu = menu;
    return menu;
}

@implementation LumexHost
- (void)openVideo:(id)sender {
    if (![_view available]) return;
    char *path = mac_dialog(NULL);
    if (path) {
        rust_open(path);
        mac_free(path);
    }
}
- (void)application:(NSApplication *)app openURLs:(NSArray<NSURL *> *)urls {
    for (NSURL *url in urls) {
        if (!url.isFileURL) continue;
        _view.pendingURL = url;
        [_window makeKeyAndOrderFront:nil];
        break;
    }
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    // Finder uses CFBundleIconFile. Give the Dock the very same image.
    NSBundle *bundle = NSBundle.mainBundle;
    NSString *name = [bundle objectForInfoDictionaryKey:@"CFBundleIconFile"];
    if (name.length) {
        NSURL *url = [bundle URLForResource:name withExtension:nil];
        NSImage *icon = url ? [[NSImage alloc] initWithContentsOfURL:url] : nil;
        if (icon.isValid) {
            NSApp.applicationIconImage = icon;
            if (_view.smoke && NSApp.applicationIconImage.isValid)
                fprintf(stderr, "MAC_APP_ICON_OK %lu representations\n",
                        (unsigned long)icon.representations.count);
        }
    }
    NSApp.mainMenu = [NSMenu new];
    NSMenu *app = submenu(@"HDR Lumex 2");
    [app addItemWithTitle:@"Hide HDR Lumex 2" action:@selector(hide:) keyEquivalent:@"h"];
    [app addItemWithTitle:@"Quit HDR Lumex 2" action:@selector(terminate:) keyEquivalent:@"q"];
    NSMenu *file = submenu(@"File");
    [file addItemWithTitle:@"Open Video…" action:@selector(openVideo:) keyEquivalent:@"o"].target = self;
    [file addItemWithTitle:@"Close" action:@selector(performClose:) keyEquivalent:@"w"];
    NSMenu *edit = submenu(@"Edit");
    [edit addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
    [_window center];
    [_window makeKeyAndOrderFront:nil];
    [_window makeFirstResponder:_view];
    [NSApp activateIgnoringOtherApps:YES];
    _started = NSProcessInfo.processInfo.systemUptime;
    _timer = [NSTimer timerWithTimeInterval:1.0/30 target:self selector:@selector(tick:)
                                   userInfo:nil repeats:YES];
    [NSRunLoop.mainRunLoop addTimer:_timer forMode:NSRunLoopCommonModes];
}
- (void)tick:(NSTimer *)timer {
    if (inPanel || _view.drawing) return;
    if (_view.smoke && (_view.passed || NSProcessInfo.processInfo.systemUptime - _started > 30)) {
        [NSApp stop:nil];
        // stop: from a timer can leave run waiting for the next input event.
        [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
                context:nil subtype:0 data1:0 data2:0] atStart:YES];
        return;
    }
    if (_view.smoke || (_window.occlusionState & NSWindowOcclusionStateVisible))
        _view.needsDisplay = YES;
}
- (BOOL)windowShouldClose:(NSWindow *)sender { return !inPanel && !_view.drawing; }
- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)app { return YES; }
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)app {
    return inPanel || _view.drawing ? NSTerminateCancel : NSTerminateNow;
}
- (void)applicationWillTerminate:(NSNotification *)note {
    [_timer invalidate];
    [_view shutdown];
}
@end

int mac_run(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        LumexHost *host = [LumexHost new];
        NSApp.delegate = host;
        NSRect visible = NSScreen.mainScreen.visibleFrame;
        NSRect frame = NSMakeRect(0, 0, MIN(1200, visible.size.width),
                                  MIN(860, visible.size.height - 40));
        if (NSIsEmptyRect(frame)) return 1;
        NSOpenGLPixelFormatAttribute attributes[] = {
            NSOpenGLPFAOpenGLProfile, NSOpenGLProfileVersion3_2Core,
            NSOpenGLPFADoubleBuffer, NSOpenGLPFAColorSize, 24,
            NSOpenGLPFAAlphaSize, 8, 0
        };
        NSOpenGLPixelFormat *format = [[NSOpenGLPixelFormat alloc] initWithAttributes:attributes];
        if (!format) return 2;
        host.view = [[LumexView alloc] initWithFrame:frame pixelFormat:format];
        if (!host.view.openGLContext) return 3;
        host.view.wantsBestResolutionOpenGLSurface = YES;
        [host.view registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
        host.view.smoke = [NSProcessInfo.processInfo.environment[@"HDR_LUMEX_MAC_SMOKE"] isEqual:@"1"];
        host.window = [[NSWindow alloc] initWithContentRect:frame
             styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskResizable |
                       NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable
             backing:NSBackingStoreBuffered defer:NO];
        host.window.releasedWhenClosed = NO;
        host.window.title = @"HDR Lumex 2";
        host.window.contentMinSize = NSMakeSize(800, 560);
        host.window.acceptsMouseMovedEvents = YES;
        host.window.contentView = host.view;
        host.window.delegate = host;
        [NSApp run];
        [host.timer invalidate];
        [host.view shutdown];
        return host.view.smoke && !host.view.passed ? 4 : 0;
    }
}
