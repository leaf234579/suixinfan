#import <AppKit/AppKit.h>

extern char *sx_recognize(const uint8_t *, size_t, const char *);
extern void sx_free(char *);

int main(void) {
    @autoreleasepool {
        NSBitmapImageRep *image = [[NSBitmapImageRep alloc]
            initWithBitmapDataPlanes:NULL pixelsWide:840 pixelsHigh:140
            bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO
            colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
        NSGraphicsContext *context = [NSGraphicsContext graphicsContextWithBitmapImageRep:image];
        if (!context) return 1;
        [NSGraphicsContext saveGraphicsState];
        [NSGraphicsContext setCurrentContext:context];
        [[NSColor whiteColor] setFill];
        NSRectFill(NSMakeRect(0, 0, 840, 140));
        NSString *sample = @"Screen translation test";
        [sample drawAtPoint:NSMakePoint(36, 36) withAttributes:@{
            NSFontAttributeName: [NSFont systemFontOfSize:52],
            NSForegroundColorAttributeName: NSColor.blackColor
        }];
        [NSGraphicsContext restoreGraphicsState];

        NSData *png = [image representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if (!png.length) return 2;
        char *result = sx_recognize(png.bytes, png.length, "en-US");
        if (!result) return 3;
        NSString *actual = [NSString stringWithUTF8String:result];
        sx_free(result);
        NSLog(@"Recognized text: %@", actual);
        return [sample isEqualToString:actual] ? 0 : 4;
    }
}
