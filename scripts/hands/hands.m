// The Mac half of the hands (hands.py): a mouse, a keyboard, what a screen
// reader sees, and extra screens, made and taken away while it runs. For
// throwaway machines only. macOS has no public way to make a screen:
// CGVirtualDisplay is the class screen sharing apps use.
//   clang -fobjc-arc -framework Cocoa scripts/hands/hands.m -o hands
// One command a line on its input, one line of JSON back.
#import <ApplicationServices/ApplicationServices.h>
#import <Cocoa/Cocoa.h>

@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(uint32_t)w height:(uint32_t)h refreshRate:(double)r;
@end
@interface CGVirtualDisplaySettings : NSObject
@property(nonatomic) uint32_t hiDPI;
@property(nonatomic, strong) NSArray *modes;
@end
@interface CGVirtualDisplayDescriptor : NSObject
@property(nonatomic, strong) dispatch_queue_t queue;
@property(nonatomic, strong) NSString *name;
@property(nonatomic) uint32_t maxPixelsWide, maxPixelsHigh, vendorID, productID, serialNum;
@property(nonatomic) CGSize sizeInMillimeters;
@end
@interface CGVirtualDisplay : NSObject
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)d;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)s;
@property(readonly, nonatomic) uint32_t displayID;
@end

static NSMutableDictionary<NSNumber *, CGVirtualDisplay *> *made;
static int next = 1;
// What the last look found, to press by number.
static NSMutableArray *seen;

static id no(NSString *why) { return @{@"error" : why}; }

// Screens

static id add(uint32_t w, uint32_t h, uint32_t scale) {
    if (!NSClassFromString(@"CGVirtualDisplay")) return no(@"this macOS has no CGVirtualDisplay");
    CGVirtualDisplayDescriptor *d = [NSClassFromString(@"CGVirtualDisplayDescriptor") new];
    d.queue = dispatch_get_main_queue();
    d.name = [NSString stringWithFormat:@"Fake screen %d", next];
    d.maxPixelsWide = w * scale;
    d.maxPixelsHigh = h * scale;
    d.sizeInMillimeters = CGSizeMake(w * 0.25, h * 0.25);
    d.vendorID = 0x4c55;
    d.productID = 0x1000 + next;
    d.serialNum = next;
    CGVirtualDisplay *v = [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
    CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
    s.hiDPI = scale > 1;
    s.modes = @[ [[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:w height:h refreshRate:60] ];
    if (!v || ![v applySettings:s]) return no(@"no screen came");
    made[@(next)] = v;
    return @{@"n" : @(next++), @"id" : @(v.displayID)};
}

static id place(int n, int x, int y) {
    CGVirtualDisplay *v = made[@(n)];
    CGDisplayConfigRef c;
    if (!v || CGBeginDisplayConfiguration(&c)) return no(@"no such screen");
    CGConfigureDisplayOrigin(c, v.displayID, x, y);
    return @{@"code" : @(CGCompleteDisplayConfiguration(c, kCGConfigureForSession))};
}

static id screens(void) {
    NSMutableArray *out = [NSMutableArray array];
    CGFloat top = NSMaxY(NSScreen.screens.firstObject.frame);
    for (NSScreen *s in NSScreen.screens) {
        uint32_t d = [s.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
        int n = 0;
        for (NSNumber *k in made)
            if (made[k].displayID == d) n = k.intValue;
        NSRect f = s.frame, v = s.visibleFrame;
        NSURL *w = [NSWorkspace.sharedWorkspace desktopImageURLForScreen:s];
        [out addObject:@{
            @"id" : @(d), @"n" : @(n), @"scale" : @(s.backingScaleFactor), @"main" : @(CGDisplayIsMain(d) != 0),
            @"rect" : @[ @(f.origin.x), @(top - NSMaxY(f)), @(f.size.width), @(f.size.height) ],
            @"area" : @[ @(v.origin.x), @(top - NSMaxY(v)), @(NSMaxX(v)), @(top - v.origin.y) ],
            @"wallpaper" : w.path ?: @"", @"asleep" : @(CGDisplayIsAsleep(d) != 0),
        }];
    }
    return out;
}

// Hands

static void mouse(CGEventType t, double x, double y, int button, int times) {
    CGEventRef e = CGEventCreateMouseEvent(NULL, t, CGPointMake(x, y), button);
    if (times) CGEventSetIntegerValueField(e, kCGMouseEventClickState, times);
    CGEventPost(kCGHIDEventTap, e);
    CFRelease(e);
}

// Command, Shift, Control and Option go down first and come up last, as on a
// keyboard. Else macOS takes them for held, and a click after Cmd+W for a
// Cmd-click (which moves menu bar icons instead of opening their menu).
static void modifiers(CGEventFlags flags, int down) {
    static const struct { CGEventFlags flag; int code; } all[] = {
        {kCGEventFlagMaskCommand, 55}, {kCGEventFlagMaskShift, 56}, {kCGEventFlagMaskControl, 59}, {kCGEventFlagMaskAlternate, 58}};
    CGEventFlags held = down ? 0 : flags;
    for (int i = 0; i < 4; i++) {
        if (!(flags & all[i].flag)) continue;
        held = down ? held | all[i].flag : held & ~all[i].flag;
        CGEventRef e = CGEventCreateKeyboardEvent(NULL, all[i].code, down);
        CGEventSetType(e, kCGEventFlagsChanged);
        CGEventSetFlags(e, held);
        CGEventPost(kCGHIDEventTap, e);
        CFRelease(e);
        usleep(12000);
    }
}

static void key(int code, CGEventFlags flags, NSString *text) {
    modifiers(flags, 1);
    for (int down = 1; down >= 0; down--) {
        CGEventRef e = CGEventCreateKeyboardEvent(NULL, code, down);
        CGEventSetFlags(e, flags);
        if (text) {
            unichar c[32];
            NSUInteger n = MIN(text.length, 32);
            [text getCharacters:c range:NSMakeRange(0, n)];
            CGEventKeyboardSetUnicodeString(e, n, c);
        }
        CGEventPost(kCGHIDEventTap, e);
        CFRelease(e);
        usleep(12000);
    }
    modifiers(flags, 0);
}

// What a screen reader sees

static id get(AXUIElementRef e, CFStringRef what) {
    CFTypeRef v = NULL;
    if (AXUIElementCopyAttributeValue(e, what, &v)) return nil;
    return CFBridgingRelease(v);
}

static NSString *words(id v) { return [v isKindOfClass:NSString.class] ? v : @""; }

static NSArray *rect(AXUIElementRef e) {
    CGPoint p = {0};
    CGSize s = {0};
    id pv = get(e, kAXPositionAttribute), sv = get(e, kAXSizeAttribute);
    if (pv) AXValueGetValue((__bridge AXValueRef)pv, kAXValueCGPointType, &p);
    if (sv) AXValueGetValue((__bridge AXValueRef)sv, kAXValueCGSizeType, &s);
    return @[ @(p.x), @(p.y), @(p.x + s.width), @(p.y + s.height) ];
}

static NSDictionary *describe(AXUIElementRef e) {
    NSString *role = words(get(e, kAXRoleAttribute));
    id value = get(e, kAXValueAttribute);
    NSString *name = words(get(e, kAXTitleAttribute));
    if (!name.length) name = words(get(e, kAXDescriptionAttribute));
    if (!name.length && [role isEqual:@"AXStaticText"]) name = words(value);
    [seen addObject:(__bridge id)e];
    return @{
        @"i" : @(seen.count - 1), @"role" : role, @"sub" : words(get(e, kAXSubroleAttribute)), @"name" : name,
        @"value" : [value isKindOfClass:NSString.class] || [value isKindOfClass:NSNumber.class] ? value : @"",
        @"enabled" : get(e, kAXEnabledAttribute) ?: @YES, @"rect" : rect(e),
        @"mark" : [role isEqual:@"AXMenuItem"] ? words(get(e, CFSTR("AXMenuItemMarkChar"))) : @"",
    };
}

static void walk(AXUIElementRef e, int depth, NSMutableArray *out) {
    if (depth > 24 || out.count > 1500) return;
    for (id c in get(e, kAXChildrenAttribute) ?: @[]) {
        AXUIElementRef x = (__bridge AXUIElementRef)c;
        NSMutableDictionary *d = [describe(x) mutableCopy];
        d[@"depth"] = @(depth);
        [out addObject:d];
        walk(x, depth + 1, out);
    }
}

static AXUIElementRef person(pid_t pid) {
    AXUIElementRef a = AXUIElementCreateApplication(pid);
    AXUIElementSetMessagingTimeout(a, 4);
    return a;
}

static id windows(pid_t pid) {
    AXUIElementRef a = person(pid);
    CFTypeRef v = NULL;
    AXError e = AXUIElementCopyAttributeValue(a, kAXWindowsAttribute, &v);
    if (e) return no([NSString stringWithFormat:@"the app didn't answer (%d)", e]);
    NSMutableArray *out = [NSMutableArray array];
    id front = get(a, kAXFrontmostAttribute), focus = get(a, kAXFocusedWindowAttribute);
    for (id w in CFBridgingRelease(v)) {
        AXUIElementRef x = (__bridge AXUIElementRef)w;
        NSMutableDictionary *d = [describe(x) mutableCopy];
        d[@"front"] = @([front boolValue] && focus && CFEqual((__bridge CFTypeRef)focus, (__bridge CFTypeRef)w));
        d[@"minimized"] = get(x, kAXMinimizedAttribute) ?: @NO;
        d[@"full"] = get(x, CFSTR("AXFullScreen")) ?: @NO;
        d[@"modal"] = get(x, kAXModalAttribute) ?: @NO;
        [out addObject:d];
    }
    CFRelease(a);
    return out;
}

// The app's item in the menu bar, and what's under it.
static id tray(pid_t pid, BOOL deep) {
    AXUIElementRef a = person(pid);
    id bar = get(a, CFSTR("AXExtrasMenuBar"));
    CFRelease(a);
    if (!bar) return @[];
    NSMutableArray *out = [NSMutableArray array];
    if (deep) {
        walk((__bridge AXUIElementRef)bar, 0, out);
    } else {
        for (id c in get((__bridge AXUIElementRef)bar, kAXChildrenAttribute) ?: @[])
            [out addObject:describe((__bridge AXUIElementRef)c)];
    }
    return out;
}

// Every window on the screen: whose, on which layer, where.
static id layers(void) {
    NSMutableArray *out = [NSMutableArray array];
    NSArray *all = CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID));
    for (NSDictionary *w in all) {
        NSDictionary *b = w[(id)kCGWindowBounds];
        [out addObject:@{
            @"pid" : w[(id)kCGWindowOwnerPID], @"who" : w[(id)kCGWindowOwnerName] ?: @"", @"layer" : w[(id)kCGWindowLayer],
            @"rect" : @[ b[@"X"], b[@"Y"], @([b[@"X"] doubleValue] + [b[@"Width"] doubleValue]), @([b[@"Y"] doubleValue] + [b[@"Height"] doubleValue]) ],
        }];
    }
    return out;
}

static id run(NSArray<NSString *> *p, NSString *rest) {
    NSString *c = p[0];
    double (^n)(int) = ^double(int i) { return (int)p.count > i ? p[i].doubleValue : 0; };
    if ([c isEqual:@"trusted"]) return @{@"trusted" : @(AXIsProcessTrusted()), @"post" : @(CGPreflightPostEventAccess()), @"see" : @(CGPreflightScreenCaptureAccess())};
    if ([c isEqual:@"add"]) return add(n(1), n(2), n(3));
    if ([c isEqual:@"remove"]) { [made removeObjectForKey:@((int)n(1))]; return @{}; }
    if ([c isEqual:@"place"]) return place(n(1), n(2), n(3));
    if ([c isEqual:@"screens"]) return screens();
    if ([c isEqual:@"layers"]) return layers();
    if ([c isEqual:@"windows"]) { [seen removeAllObjects]; return windows(n(1)); }
    if ([c isEqual:@"tray"]) { [seen removeAllObjects]; return tray(n(1), n(2)); }
    if ([c isEqual:@"under"]) {
        if (n(1) >= seen.count) return no(@"look again");
        NSMutableArray *out = [NSMutableArray array];
        walk((__bridge AXUIElementRef)seen[(int)n(1)], 0, out);
        return out;
    }
    if ([c isEqual:@"do"]) {
        if (n(1) >= seen.count) return no(@"look again");
        AXError e = AXUIElementPerformAction((__bridge AXUIElementRef)seen[(int)n(1)], (__bridge CFStringRef)p[2]);
        return @{@"code" : @(e)};
    }
    if ([c isEqual:@"set"]) {
        if (n(1) >= seen.count) return no(@"look again");
        AXError e = AXUIElementSetAttributeValue((__bridge AXUIElementRef)seen[(int)n(1)], (__bridge CFStringRef)p[2], n(3) ? kCFBooleanTrue : kCFBooleanFalse);
        return @{@"code" : @(e)};
    }
    if ([c isEqual:@"front"]) return @{@"ok" : @([[NSRunningApplication runningApplicationWithProcessIdentifier:n(1)] activateWithOptions:NSApplicationActivateAllWindows])};
    if ([c isEqual:@"move"]) { mouse(kCGEventMouseMoved, n(1), n(2), 0, 0); return @{}; }
    if ([c isEqual:@"down"]) { mouse(kCGEventLeftMouseDown, n(1), n(2), 0, MAX(n(3), 1)); return @{}; }
    if ([c isEqual:@"pull"]) { mouse(kCGEventLeftMouseDragged, n(1), n(2), 0, 1); return @{}; }
    if ([c isEqual:@"up"]) { mouse(kCGEventLeftMouseUp, n(1), n(2), 0, MAX(n(3), 1)); return @{}; }
    if ([c isEqual:@"wheel"]) {
        CGEventRef e = CGEventCreateScrollWheelEvent(NULL, kCGScrollEventUnitPixel, 1, (int)n(1));
        CGEventPost(kCGHIDEventTap, e);
        CFRelease(e);
        return @{};
    }
    if ([c isEqual:@"key"]) { key(n(1), (CGEventFlags)n(2), nil); return @{}; }
    if ([c isEqual:@"type"]) {
        for (NSUInteger i = 0; i < rest.length;) {
            NSRange r = [rest rangeOfComposedCharacterSequenceAtIndex:i];
            key(0, 0, [rest substringWithRange:r]);
            i = NSMaxRange(r);
        }
        return @{};
    }
    return no(@"what?");
}

// Someone else's app with a window as big as the main screen has room for.
static void cover(void) {
    [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
    static NSWindow *w;
    w = [[NSWindow alloc] initWithContentRect:NSScreen.screens.firstObject.visibleFrame
                                    styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskResizable
                                      backing:NSBackingStoreBuffered
                                        defer:NO];
    w.title = @"Something else";
    [w setFrame:NSScreen.screens.firstObject.visibleFrame display:YES];
    [w makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    [NSApp run];
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc > 1 && !strcmp(argv[1], "cover")) {
            [NSApplication sharedApplication];
            cover();
        }
        made = [NSMutableDictionary new];
        seen = [NSMutableArray new];
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        dispatch_async(dispatch_get_global_queue(0, 0), ^{
            static char line[4096];
            while (fgets(line, sizeof line, stdin)) {
                @autoreleasepool {
                    NSString *s = [@(line) stringByTrimmingCharactersInSet:NSCharacterSet.newlineCharacterSet];
                    NSRange r = [s rangeOfString:@" "];
                    NSString *rest = r.length ? [s substringFromIndex:NSMaxRange(r)] : @"";
                    __block id out;
                    dispatch_sync(dispatch_get_main_queue(), ^{ out = run([s componentsSeparatedByString:@" "], rest); });
                    NSData *j = [NSJSONSerialization dataWithJSONObject:out options:0 error:nil];
                    fwrite(j.bytes, 1, j.length, stdout);
                    fputc('\n', stdout);
                    fflush(stdout);
                }
            }
            exit(0);
        });
        [NSApp run];
    }
}
