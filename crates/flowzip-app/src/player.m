// The player's picture and frosted panels, below its page: see player.rs. All of it is called on the
// main thread.
#import <AVFoundation/AVFoundation.h>
#import <AppKit/AppKit.h>
#import <OpenGL/gl3.h>
#import <WebKit/WebKit.h>
#import <dlfcn.h>

// ---- What is used of libmpv's client and render interfaces (2.x), found at run time.

typedef struct mpv_handle mpv_handle;
typedef struct mpv_render_context mpv_render_context;
typedef struct { int type; void *data; } mpv_render_param;
typedef struct { void *(*get_proc_address)(void *, const char *); void *ctx; } mpv_opengl_init_params;
typedef struct { int fbo, w, h, internal_format; } mpv_opengl_fbo;
enum { API_TYPE = 1, GL_INIT = 2, GL_FBO = 3, FLIP_Y = 4 };
typedef struct { int id, error; uint64_t about; void *data; } mpv_event;
typedef struct { int reason, error; } mpv_end;
typedef struct mpv_node { union { char *string; int flag; int64_t number; double real; struct mpv_list *list; struct mpv_bytes *bytes; } u; int format; } mpv_node;
typedef struct mpv_list { int count; mpv_node *values; char **keys; } mpv_list;
typedef struct mpv_bytes { void *data; size_t size; } mpv_bytes;
enum { NODE_STRING = 1, NODE_NUMBER = 4, NODE_ARRAY = 7, NODE_MAP = 8, NODE_BYTES = 9 };
enum { NOTHING = 0, FILE_ENDED = 7, FILE_LOADED = 8, BY_ERROR = 4 };
enum { FORMAT_FLAG = 3, FORMAT_DOUBLE = 5 };

static struct {
    mpv_handle *(*create)(void);
    int (*set_option_string)(mpv_handle *, const char *, const char *);
    int (*initialize)(mpv_handle *);
    int (*command_async)(mpv_handle *, uint64_t, const char **);
    int (*command)(mpv_handle *, const char **);
    int (*command_node)(mpv_handle *, mpv_node *, mpv_node *);
    void (*free_node)(mpv_node *);
    mpv_event *(*wait_event)(mpv_handle *, double);
    int (*set_property_string)(mpv_handle *, const char *, const char *);
    int (*get_property)(mpv_handle *, const char *, int, void *);
    char *(*get_property_string)(mpv_handle *, const char *);
    void (*free)(void *);
    int (*render_create)(mpv_render_context **, mpv_handle *, mpv_render_param *);
    int (*render)(mpv_render_context *, mpv_render_param *);
    void (*render_callback)(mpv_render_context *, void (*)(void *), void *);
    void (*swapped)(mpv_render_context *);
    void (*render_free)(mpv_render_context *);
    uint64_t (*update)(mpv_render_context *);
} mpv;
static mpv_handle *engine;

static BOOL find_mpv(void) {
    static int found = -1;
    if (found >= 0) return found;
    found = 0;
    // FlowZip's own, in the app; else the user's.
    NSString *own = [NSBundle.mainBundle.privateFrameworksPath stringByAppendingPathComponent:@"libmpv.dylib"];
    void *lib = own ? dlopen(own.fileSystemRepresentation, RTLD_NOW) : NULL;
    for (const char **at = (const char *[]){"/opt/homebrew/lib/libmpv.2.dylib", "/usr/local/lib/libmpv.2.dylib", NULL}; !lib && *at; at++) lib = dlopen(*at, RTLD_NOW);
    if (!lib) return NO;
#define GET(field, name) if (!(*(void **)&mpv.field = dlsym(lib, "mpv_" name))) return NO
    GET(create, "create"); GET(set_option_string, "set_option_string"); GET(initialize, "initialize");
    GET(command_async, "command_async"); GET(command, "command"); GET(command_node, "command_node"); GET(free_node, "free_node_contents"); GET(wait_event, "wait_event"); GET(set_property_string, "set_property_string");
    GET(get_property, "get_property"); GET(get_property_string, "get_property_string"); GET(free, "free");
    GET(render_create, "render_context_create"); GET(render, "render_context_render");
    GET(render_callback, "render_context_set_update_callback"); GET(swapped, "render_context_report_swap");
    GET(update, "render_context_update"); GET(render_free, "render_context_free");
#undef GET
    return found = 1;
}

static void *gl_function(void *unused, const char *name) {
    (void)unused;
    return dlsym(RTLD_DEFAULT, name);
}

@interface MpvLayer : CAOpenGLLayer
@property mpv_render_context *render;
- (void)prepare;
@end

static void new_frame(void *layer) {
    MpvLayer *l = (__bridge MpvLayer *)layer;
    // mpv has to be asked what is new, or it draws nothing that changes while it is paused.
    dispatch_async(dispatch_get_main_queue(), ^{
        if (l.render && mpv.update(l.render) & 1) [l setNeedsDisplay];
    });
}

@implementation MpvLayer {
    CGLPixelFormatObj format;
    CGLContextObj context;
}
// Not when it is first drawn: a file that mpv opens before there is anything to draw on gets no picture.
- (void)prepare {
    CGLPixelFormatAttribute want[] = {kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_3_2_Core, kCGLPFAAccelerated, kCGLPFADoubleBuffer, kCGLPFAAllowOfflineRenderers, 0};
    GLint n = 0;
    CGLChoosePixelFormat(want, &format, &n);
    CGLCreateContext(format, NULL, &context);
    CGLSetCurrentContext(context);
    mpv_opengl_init_params gl = {gl_function, NULL};
    mpv_render_param with[] = {{API_TYPE, "opengl"}, {GL_INIT, &gl}, {0, NULL}};
    mpv_render_context *render = NULL;
    int said = mpv.render_create(&render, engine, with);
    if (said < 0) NSLog(@"mpv can't draw: %d", said);
    self.render = render;
    if (render) mpv.render_callback(render, new_frame, (__bridge void *)self);
}
- (CGLPixelFormatObj)copyCGLPixelFormatForDisplayMask:(uint32_t)mask { return CGLRetainPixelFormat(format); }
- (CGLContextObj)copyCGLContextForPixelFormat:(CGLPixelFormatObj)f { return CGLRetainContext(context); }
- (void)drawInCGLContext:(CGLContextObj)gl pixelFormat:(CGLPixelFormatObj)pixels forLayerTime:(CFTimeInterval)t displayTime:(const CVTimeStamp *)at {
    GLint fbo = 0, view[4] = {0};
    glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &fbo);
    glGetIntegerv(GL_VIEWPORT, view);
    if (self.render) {
        mpv_opengl_fbo into = {fbo, view[2], view[3], 0};
        int flip = 1;
        mpv_render_param with[] = {{GL_FBO, &into}, {FLIP_Y, &flip}, {0, NULL}};
        mpv.render(self.render, with);
    } else {
        glClearColor(0, 0, 0, 1);
        glClear(GL_COLOR_BUFFER_BIT);
    }
    [super drawInCGLContext:gl pixelFormat:pixels forLayerTime:t displayTime:at];
    if (self.render) mpv.swapped(self.render);
}
@end

// ---- The window's layers

static NSView *video, *panes;
static WKWebView *page;
static MpvLayer *drawn;
static AVPlayer *apple;
static AVPlayerLayer *apple_layer;
static NSMutableDictionary<NSString *, NSView *> *frosted;

@interface Flipped : NSView
@end
@implementation Flipped
- (BOOL)isFlipped { return YES; }
- (NSView *)hitTest:(NSPoint)p { return nil; }
@end

static WKWebView *web_in(NSView *view) {
    if ([view isKindOfClass:WKWebView.class]) return (WKWebView *)view;
    for (NSView *v in view.subviews) {
        WKWebView *found = web_in(v);
        if (found) return found;
    }
    return nil;
}

bool fz_has_mpv(void) {
    return find_mpv();
}

void fz_attach(void *w) {
    NSWindow *window = (__bridge NSWindow *)w;
    page = web_in(window.contentView);
    window.backgroundColor = NSColor.blackColor;
    window.opaque = YES;
    NSView *in = page.superview;
    frosted = [NSMutableDictionary new];
    video = [[Flipped alloc] initWithFrame:in.bounds];
    video.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    video.wantsLayer = YES;
    video.layer.backgroundColor = NSColor.blackColor.CGColor;
    [in addSubview:video positioned:NSWindowBelow relativeTo:page];
    Flipped *inner = [[Flipped alloc] initWithFrame:in.bounds];
    inner.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [in addSubview:inner positioned:NSWindowBelow relativeTo:page];
    panes = inner;


    // A window before this one took the engine's picture with it.
    if (engine && drawn.render) {
        mpv.render_free(drawn.render);
        drawn.render = NULL;
    }
    if (!engine && find_mpv()) {
        setlocale(LC_NUMERIC, "C");
        engine = mpv.create();
        const char *options[][2] = {{"vo", "libmpv"}, {"hwdec", "auto-safe"}, {"keep-open", "yes"}, {"osc", "no"}, {"input-default-bindings", "no"}, {"ytdl", "no"}, {"config", "no"}, {"volume-max", "200"}, {"audio-fallback-to-null", "yes"}, {"network-timeout", "0"}, {"sub-auto", "fuzzy"}, {"reset-on-next-file", "sub-delay"}, {"sub-font", "Helvetica Neue"}};
        for (size_t i = 0; i < sizeof options / sizeof *options; i++) mpv.set_option_string(engine, options[i][0], options[i][1]);
        if (mpv.initialize(engine) < 0) engine = NULL;
    }
    if (engine) {
        drawn = [MpvLayer layer];
        [drawn prepare];
        drawn.asynchronous = NO;
        drawn.frame = video.bounds;
        drawn.contentsScale = window.backingScaleFactor;
        drawn.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
        drawn.needsDisplayOnBoundsChange = YES;
        [video.layer addSublayer:drawn];
        [drawn setNeedsDisplay];
    } else {
        apple = [AVPlayer new];
        apple_layer = [AVPlayerLayer playerLayerWithPlayer:apple];
        apple_layer.frame = video.bounds;
        apple_layer.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
        [video.layer addSublayer:apple_layer];
    }
}

// The frosted panel behind the controls, as macOS has it on its own players.
void fz_panel(const char *id, double x, double y, double w, double h, double r, bool shown) {
    NSString *name = @(id);
    NSView *one = frosted[name];
    BOOL new = !one;
    if (new) {
        NSVisualEffectView *frost = [NSVisualEffectView new];
        frost.material = NSVisualEffectMaterialHUDWindow;
        frost.blendingMode = NSVisualEffectBlendingModeWithinWindow;
        frost.state = NSVisualEffectStateActive;
        frost.appearance = [NSAppearance appearanceNamed:NSAppearanceNameVibrantDark];
        frost.wantsLayer = YES;
        frost.layer.cornerRadius = r;
        frost.layer.cornerCurve = kCACornerCurveContinuous;
        frost.layer.masksToBounds = YES;
        frost.layer.borderWidth = 1;
        frost.layer.borderColor = [NSColor colorWithWhite:1 alpha:.14].CGColor;
        frost.alphaValue = 0;
        one = frosted[name] = frost;
        [panes addSubview:one];
    }
    NSRect to = NSMakeRect(x, y, w, h);
    static NSMutableSet *wanted;
    if (!wanted) wanted = [NSMutableSet new];
    if (shown) [wanted addObject:name];
    else [wanted removeObject:name];
    if (new || one.hidden) one.frame = to;
    if (shown) one.hidden = NO;
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *c) {
        c.duration = shown ? .18 : .15;
        c.allowsImplicitAnimation = YES;
        if (shown) one.animator.frame = to;
        one.animator.alphaValue = shown ? 1 : 0;
    } completionHandler:^{
        // It may have been asked for again meanwhile.
        if (![wanted containsObject:name]) one.hidden = YES;
    }];
}

// ---- What the page asks for

// Why the last file can't be played, and how many were opened.
static NSString *const unplayable = @"This file can't be played. It may be damaged, or not be a video or a song.";
static NSString *trouble;
static int opened;

/** Take what mpv has to say. It stops listening once a thousand answers wait for somebody. */
static void hear(void) {
    if (!engine) return;
    for (mpv_event *e; (e = mpv.wait_event(engine, 0))->id != NOTHING;) {
        if (e->id == FILE_LOADED) {
            trouble = nil;
            opened++;
        } else if (e->id == FILE_ENDED && ((mpv_end *)e->data)->reason == BY_ERROR)
            trouble = unplayable;
    }
}

/** What is wrong with the file at `path` before anybody tries to play it. */
static NSString *wrong_with(NSString *path) {
    BOOL folder = NO;
    NSFileManager *files = NSFileManager.defaultManager;
    if (![files fileExistsAtPath:path isDirectory:&folder]) return @"The file was moved or deleted.";
    if (folder) return @"This is a folder, not a video or a song.";
    if (![files isReadableFileAtPath:path]) return @"FlowZip isn't allowed to read this file.";
    if ([files attributesOfItemAtPath:path error:nil].fileSize == 0) return @"This file is empty.";
    return nil;
}

/** Show the subtitles in the file at `path`. What is wrong with it, or nothing. */
char *fz_subtitles(const char *path) {
    NSString *wrong = wrong_with(@(path));
    const char *add[] = {"sub-add", path, "select", NULL};
    if (!wrong && (!engine || mpv.command(engine, add) < 0)) wrong = @"There are no subtitles in it.";
    hear();
    return strdup(wrong.UTF8String ?: "");
}

/** Save the picture that is shown as the PNG `path`. mpv as FlowZip brings it has nothing to write one with. */
void fz_shot(const char *path) {
    if (!engine) return;
    mpv_node words[2] = {{.u.string = "screenshot-raw", .format = NODE_STRING}, {.u.string = "video", .format = NODE_STRING}};
    mpv_list list = {2, words, NULL};
    mpv_node asked = {.u.list = &list, .format = NODE_ARRAY}, got = {0};
    if (mpv.command_node(engine, &asked, &got) < 0) return;
    int64_t w = 0, h = 0, stride = 0;
    mpv_bytes *bytes = NULL;
    for (int i = 0; got.format == NODE_MAP && i < got.u.list->count; i++) {
        const char *key = got.u.list->keys[i];
        mpv_node *v = &got.u.list->values[i];
        if (!strcmp(key, "w")) w = v->u.number;
        else if (!strcmp(key, "h")) h = v->u.number;
        else if (!strcmp(key, "stride")) stride = v->u.number;
        else if (!strcmp(key, "data") && v->format == NODE_BYTES) bytes = v->u.bytes;
    }
    // Blue, green, red and a byte that says nothing.
    if (bytes && w > 0 && h > 0 && stride >= w * 4 && bytes->size >= (size_t)(stride * h)) {
        CGColorSpaceRef rgb = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef into = CGBitmapContextCreate(bytes->data, w, h, 8, stride, rgb, kCGImageAlphaNoneSkipFirst | kCGBitmapByteOrder32Little);
        CGImageRef image = into ? CGBitmapContextCreateImage(into) : NULL;
        if (image) {
            NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:image];
            [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:@(path) atomically:YES];
            CGImageRelease(image);
        }
        if (into) CGContextRelease(into);
        CGColorSpaceRelease(rgb);
    }
    mpv.free_node(&got);
}

static void ask(const char *a, const char *b, const char *c) {
    const char *all[] = {a, b, c, NULL};
    mpv.command_async(engine, 0, all);
}

void fz_do(const char *what_, const char *value) {
    NSString *what = @(what_), *v = @(value);
    if ([what isEqual:@"open"]) {
        trouble = wrong_with(v);
        if (trouble) {
            if (engine) ask("stop", NULL, NULL);
            else [apple replaceCurrentItemWithPlayerItem:nil];
            hear();
            return;
        }
    }
    hear();
    if ([what isEqual:@"stream"]) trouble = nil;
    if ([what isEqual:@"stop"]) {
        trouble = nil;
        if (engine) ask("stop", NULL, NULL);
        else [apple replaceCurrentItemWithPlayerItem:nil];
        return;
    }
    if (engine) {
        if ([what isEqual:@"sound"]) {
            // Beside what is opened next.
            mpv.command_async(engine, 0, (const char *[]){"change-list", "audio-files", "clr", "", NULL});
            if (*value) mpv.command_async(engine, 0, (const char *[]){"change-list", "audio-files", "append", value, NULL});
        } else if ([what isEqual:@"open"] || [what isEqual:@"stream"]) ask("loadfile", value, NULL);
        else if ([what isEqual:@"seek"]) ask("seek", value, "absolute");
        else if ([what isEqual:@"skip"]) ask("seek", value, "relative+exact");
        else if ([what isEqual:@"frame"]) ask("frame-step", NULL, NULL);
        else mpv.set_property_string(engine, what_, value); // pause, volume, mute, speed, sid, aid, sub-delay...
        return;
    }
    CMTime (^at)(double) = ^(double s) { return CMTimeMakeWithSeconds(s, 600); };
    if ([what isEqual:@"open"]) {
        [apple replaceCurrentItemWithPlayerItem:[AVPlayerItem playerItemWithURL:[NSURL fileURLWithPath:v]]];
        [apple play];
    } else if ([what isEqual:@"seek"]) [apple seekToTime:at(v.doubleValue)];
    else if ([what isEqual:@"skip"]) [apple seekToTime:at(CMTimeGetSeconds(apple.currentTime) + v.doubleValue) toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero];
    else if ([what isEqual:@"pause"]) apple.rate = [v isEqual:@"yes"] ? 0 : 1;
    else if ([what isEqual:@"speed"]) apple.rate = v.floatValue;
    else if ([what isEqual:@"volume"]) apple.volume = MIN(1, v.floatValue / 100);
}

/// The fonts there are, a line each.
char *fz_fonts(void) {
    NSMutableArray *all = [NSMutableArray new];
    for (NSString *name in NSFontManager.sharedFontManager.availableFontFamilies)
        if (![name hasPrefix:@"."]) [all addObject:name];
    return strdup([all componentsJoinedByString:@"\n"].UTF8String);
}

char *fz_state(void) {
    NSMutableDictionary *now = [NSMutableDictionary new];
    hear();
    now[@"opened"] = @(opened);
    if (engine) {
        double d;
        int flag;
        now[@"engine"] = @"mpv";
        for (NSString *name in @[@"time-pos", @"duration", @"volume", @"speed", @"video-rotate", @"sub-delay", @"sub-scale", @"audio-delay", @"container-fps", @"estimated-vf-fps", @"frame-drop-count"])
            if (mpv.get_property(engine, name.UTF8String, FORMAT_DOUBLE, &d) >= 0 && isfinite(d)) now[name] = @(d);
        for (NSString *name in @[@"pause", @"eof-reached", @"seeking"])
            if (mpv.get_property(engine, name.UTF8String, FORMAT_FLAG, &flag) >= 0) now[name] = flag == 1 ? @YES : @NO;
        for (NSString *name in @[@"media-title", @"metadata", @"track-list", @"sub-text", @"sub-font", @"sub-ass-override", @"af", @"hwdec-current", @"video-codec", @"audio-codec-name", @"file-format", @"width", @"height"]) {
            char *said = mpv.get_property_string(engine, name.UTF8String);
            if (said) now[name] = @(said);
            mpv.free(said);
        }
    } else {
        double t = CMTimeGetSeconds(apple.currentTime), all = CMTimeGetSeconds(apple.currentItem.duration);
        now[@"engine"] = @"AVFoundation";
        now[@"time-pos"] = isfinite(t) ? @(t) : @0;
        now[@"duration"] = isfinite(all) ? @(all) : @0;
        now[@"pause"] = apple.rate == 0 ? @YES : @NO;
        now[@"volume"] = @(apple.volume * 100);
        if (apple.currentItem.error) now[@"error"] = unplayable;
        now[@"media-title"] = [[(AVURLAsset *)apple.currentItem.asset URL] lastPathComponent] ?: @"";
    }
    if (trouble) now[@"error"] = trouble;
    NSMutableArray *g = [NSMutableArray new];
    for (NSString *k in frosted) [g addObject:[NSString stringWithFormat:@"%@ %@ %@ %.1f", k, frosted[k].className, NSStringFromRect(frosted[k].frame), frosted[k].hidden ? 0 : frosted[k].alphaValue]];
    now[@"panels"] = g;
    NSData *said = [NSJSONSerialization dataWithJSONObject:now options:0 error:nil];
    return strndup(said.bytes, said.length);
}
