// A small app with a window: labels, buttons, a field, a slider, rules for places and a view that paints itself.
#include "kit.h"
@interface Sky : NSView { int dots; NSPoint at[32]; } @end
@implementation Sky
- (void)drawRect:(NSRect)r { NSRect b = [self bounds]; NSBezierPath *p = [NSBezierPath bezierPathWithRoundedRect:b xRadius:14 yRadius:14]; [[[NSGradient alloc] initWithStartingColor:[NSColor systemOrangeColor] endingColor:[NSColor systemBlueColor]] drawInBezierPath:p angle:90];
  [[NSColor whiteColor] setFill]; for (int i = 0; i < dots; i++) [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(at[i].x - 6, at[i].y - 6, 12, 12)] fill];
  [@"Click here" drawAtPoint:(NSPoint){16, 12} withAttributes:@{ @"NSFont": [NSFont boldSystemFontOfSize:15], @"NSColor": [NSColor whiteColor] }]; }
- (void)mouseDown:(NSEvent *)e { if (dots < 32) at[dots++] = [self convertPoint:[e locationInWindow] fromView:nil]; [self setNeedsDisplay:YES]; printf("dot %.0f %.0f\n", at[dots-1].x, at[dots-1].y); }
@end
@interface App : NSObject { NSWindow *w; NSTextField *hello, *name; NSSlider *size; NSButton *loud; } @end
@implementation App
- (void)greet:(id)s { [hello setStringValue:[NSString stringWithFormat:loud.state ? @"HELLO %@!" : @"Hello %@", name.stringValue]]; printf("%s\n", [hello.stringValue UTF8String]); }
- (void)sized:(id)s { hello.font = [NSFont systemFontOfSize:size.doubleValue weight:0.4]; printf("size %.0f\n", size.doubleValue); }
- (void)controlTextDidChange:(id)n { printf("typed %s\n", [name.stringValue UTF8String]); }
- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(id)a { return YES; }
- (void)applicationDidFinishLaunching:(id)n {
  w = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 420, 320) styleMask:15 backing:2 defer:NO]; w.title = @"Hello from the Mac"; NSView *c = w.contentView;
  hello = [NSTextField labelWithString:@"Hello"]; hello.font = [NSFont systemFontOfSize:22 weight:0.4]; name = [NSTextField textFieldWithString:@""]; name.placeholderString = @"Your name"; name.delegate = self;
  size = [NSSlider sliderWithValue:22 minValue:12 maxValue:40 target:self action:@selector(sized:)]; loud = [NSButton checkboxWithTitle:@"Loud" target:nil action:0]; NSButton *go = [NSButton buttonWithTitle:@"Greet" target:self action:@selector(greet:)]; go.keyEquivalent = @"\r";
  NSStackView *row = [NSStackView stackViewWithViews:@[name, loud, go]]; row.spacing = 12; Sky *sky = [[Sky alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)];
  NSStackView *all = [NSStackView stackViewWithViews:@[hello, row, size, sky]]; all.orientation = 1; all.alignment = 5; all.spacing = 14; all.translatesAutoresizingMaskIntoConstraints = NO; [c addSubview:all];
  [NSLayoutConstraint activateConstraints:@[[all.leadingAnchor constraintEqualToAnchor:c.leadingAnchor constant:20], [all.trailingAnchor constraintEqualToAnchor:c.trailingAnchor constant:-20], [all.topAnchor constraintEqualToAnchor:c.topAnchor constant:20], [all.bottomAnchor constraintEqualToAnchor:c.bottomAnchor constant:-20], [row.widthAnchor constraintEqualToAnchor:all.widthAnchor constant:0], [sky.widthAnchor constraintEqualToAnchor:all.widthAnchor constant:0], [size.widthAnchor constraintEqualToConstant:200]]];
  NSMenu *bar = [NSMenu new], *app = [[NSMenu alloc] initWithTitle:@"Hello"], *ed = [[NSMenu alloc] initWithTitle:@"Edit"]; [bar addItemWithTitle:@"" action:0 keyEquivalent:@""].submenu = app; [app addItemWithTitle:@"Quit Hello" action:@selector(terminate:) keyEquivalent:@"q"]; [bar addItemWithTitle:@"Edit" action:0 keyEquivalent:@""].submenu = ed; [ed addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"]; [ed addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"]; [ed addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"]; [ed addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"]; [NSApplication sharedApplication].mainMenu = bar;
  [w center]; [w makeKeyAndOrderFront:nil]; printf("open\n"); fflush(stdout); }
@end
int main(void) { @autoreleasepool { NSApplication *a = [NSApplication sharedApplication]; static App *d; d = [App new]; a.delegate = d; [a run]; } return 0; }
