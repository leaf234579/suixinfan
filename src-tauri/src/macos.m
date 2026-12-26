#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <ServiceManagement/ServiceManagement.h>
#import <Vision/Vision.h>

// Return an owned UTF-8 buffer, even for a successful empty recognition.
char *sx_recognize(const uint8_t *bytes, size_t length, const char *language) {
    @autoreleasepool {
        NSData *png = [NSData dataWithBytesNoCopy:(void *)bytes length:length freeWhenDone:NO];
        VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithData:png options:@{}];
        VNRecognizeTextRequest *request = [VNRecognizeTextRequest new];
        request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
        request.usesLanguageCorrection = YES;
        NSString *lang = [NSString stringWithUTF8String:language];
        if (!lang.length || [lang isEqualToString:@"auto"]) {
            request.automaticallyDetectsLanguage = YES;
        } else {
            request.recognitionLanguages = @[lang];
        }
        if (![handler performRequests:@[request] error:nil]) return NULL;
        NSMutableArray *lines = [NSMutableArray array];
        for (VNRecognizedTextObservation *line in request.results) {
            VNRecognizedText *best = [line topCandidates:1].firstObject;
            if (best.string.length) [lines addObject:best.string];
        }
        return strdup([lines componentsJoinedByString:@"\n"].UTF8String);
    }
}

void sx_free(char *value) { free(value); }

bool sx_autostart(bool enabled) {
    @autoreleasepool {
        SMAppService *service = SMAppService.mainAppService;
        if (enabled) {
            if (service.status == SMAppServiceStatusEnabled) return true;
            return [service registerAndReturnError:nil] && service.status == SMAppServiceStatusEnabled;
        }
        return service.status == SMAppServiceStatusNotRegistered || [service unregisterAndReturnError:nil];
    }
}

bool sx_screen_access(void) {
    return CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess();
}

static double sx_scale(void) {
    CGDirectDisplayID display = CGMainDisplayID();
    CGDisplayModeRef mode = CGDisplayCopyDisplayMode(display);
    if (!mode) return 1;
    double scale = (double)CGDisplayModeGetPixelWidth(mode) / CGDisplayModeGetWidth(mode);
    CGDisplayModeRelease(mode);
    return scale;
}

// Only consider ordinary windows on the main display, in front-to-back order.
int64_t sx_window(int32_t *rect) {
    @autoreleasepool {
        NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
            kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
        for (NSDictionary *entry in windows) {
            if ([entry[(__bridge id)kCGWindowLayer] intValue] != 0 ||
                [entry[(__bridge id)kCGWindowOwnerPID] intValue] == NSProcessInfo.processInfo.processIdentifier) continue;
            CGRect bounds;
            if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)entry[(__bridge id)kCGWindowBounds], &bounds)) continue;
            CGRect visible = CGRectIntersection(bounds, CGDisplayBounds(CGMainDisplayID()));
            if (CGRectIsNull(visible) || visible.size.width < 100 || visible.size.height < 100) continue;
            double scale = sx_scale();
            rect[0] = lround(visible.origin.x * scale);
            rect[1] = lround(visible.origin.y * scale);
            rect[2] = lround(visible.size.width * scale);
            rect[3] = lround(visible.size.height * scale);
            return [entry[(__bridge id)kCGWindowNumber] longLongValue];
        }
        return 0;
    }
}

bool sx_scroll(int32_t x, int32_t y, int32_t height) {
    @autoreleasepool {
        if (!AXIsProcessTrusted()) return false;
        double scale = sx_scale();
        CGPoint point = CGPointMake(x / scale, y / scale);
        CGEventRef event = CGEventCreateScrollWheelEvent(NULL, kCGScrollEventUnitPixel, 1,
            -(int32_t)(height * 0.55 / scale));
        if (!event) return false;
        CGEventSetLocation(event, point);
        CGEventPost(kCGHIDEventTap, event);
        CFRelease(event);
        return true;
    }
}
