// The little part of AppKit's interface the tests need, written down by hand.
#include <objc/NSObject.h>
#include <stdio.h>
typedef double CGFloat; typedef struct { CGFloat x, y; } NSPoint; typedef struct { CGFloat width, height; } NSSize; typedef struct { NSPoint origin; NSSize size; } NSRect;
static inline NSRect NSMakeRect(CGFloat x, CGFloat y, CGFloat w, CGFloat h) { NSRect r = {{x, y}, {w, h}}; return r; }
@class NSString, NSArray, NSColor, NSFont, NSWindow, NSView, NSMenu, NSLayoutAnchor;
@interface NSString : NSObject + (id)stringWithFormat:(NSString *)f, ...; - (const char *)UTF8String; - (void)drawAtPoint:(NSPoint)p withAttributes:(id)a; @end
@interface NSConstantString : NSString @end
@interface NSArray : NSObject + (id)arrayWithObjects:(const id *)o count:(NSUInteger)n; - (id)objectAtIndexedSubscript:(NSUInteger)i; @end
@interface NSDictionary : NSObject + (id)dictionaryWithObjects:(const id *)o forKeys:(const id *)k count:(NSUInteger)n; @end
@interface NSColor : NSObject + (NSColor *)systemOrangeColor; + (NSColor *)systemBlueColor; + (NSColor *)whiteColor; + (NSColor *)colorWithRed:(CGFloat)r green:(CGFloat)g blue:(CGFloat)b alpha:(CGFloat)a; - (void)set; - (void)setFill; @end
@interface NSFont : NSObject + (NSFont *)systemFontOfSize:(CGFloat)s weight:(CGFloat)w; + (NSFont *)boldSystemFontOfSize:(CGFloat)s; @end
@interface NSEvent : NSObject - (NSPoint)locationInWindow; - (NSString *)characters; @end
@interface NSResponder : NSObject - (void)mouseDown:(NSEvent *)e; - (void)keyDown:(NSEvent *)e; @end
@interface NSLayoutConstraint : NSObject + (void)activateConstraints:(NSArray *)a; @end
@interface NSLayoutAnchor : NSObject - (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a constant:(CGFloat)c; - (NSLayoutConstraint *)constraintEqualToConstant:(CGFloat)c; @end
@interface NSView : NSResponder - (id)initWithFrame:(NSRect)f; - (NSRect)bounds; - (void)addSubview:(NSView *)v; - (void)setNeedsDisplay:(BOOL)b; - (NSPoint)convertPoint:(NSPoint)p fromView:(NSView *)v; @property BOOL translatesAutoresizingMaskIntoConstraints; @property (readonly) NSLayoutAnchor *leadingAnchor, *trailingAnchor, *topAnchor, *bottomAnchor, *widthAnchor, *heightAnchor; @end
@interface NSControl : NSView @property (copy) NSString *stringValue; @property double doubleValue; @property (strong) NSFont *font; @property (weak) id target; @property SEL action; @end
@interface NSTextField : NSControl + (NSTextField *)labelWithString:(NSString *)s; + (NSTextField *)textFieldWithString:(NSString *)s; @property (copy) NSString *placeholderString; @property (weak) id delegate; @end
@interface NSButton : NSControl + (NSButton *)buttonWithTitle:(NSString *)t target:(id)o action:(SEL)a; + (NSButton *)checkboxWithTitle:(NSString *)t target:(id)o action:(SEL)a; @property NSInteger state; @property (copy) NSString *keyEquivalent; @end
@interface NSSlider : NSControl + (NSSlider *)sliderWithValue:(double)v minValue:(double)a maxValue:(double)b target:(id)o action:(SEL)s; @end
@interface NSStackView : NSView + (NSStackView *)stackViewWithViews:(NSArray *)a; @property NSInteger orientation; @property CGFloat spacing; @property NSInteger alignment; @end
@interface NSBezierPath : NSObject + (NSBezierPath *)bezierPathWithOvalInRect:(NSRect)r; + (NSBezierPath *)bezierPathWithRoundedRect:(NSRect)r xRadius:(CGFloat)x yRadius:(CGFloat)y; - (void)fill; @end
@interface NSGradient : NSObject - (id)initWithStartingColor:(NSColor *)a endingColor:(NSColor *)b; - (void)drawInBezierPath:(NSBezierPath *)p angle:(CGFloat)a; @end
@interface NSWindow : NSResponder - (id)initWithContentRect:(NSRect)r styleMask:(NSUInteger)m backing:(NSUInteger)b defer:(BOOL)d; @property (copy) NSString *title; @property (strong) NSView *contentView; - (void)center; - (void)makeKeyAndOrderFront:(id)s; @end
@interface NSMenuItem : NSObject @property (strong) NSMenu *submenu; @end
@interface NSMenu : NSObject - (id)initWithTitle:(NSString *)t; - (NSMenuItem *)addItemWithTitle:(NSString *)t action:(SEL)a keyEquivalent:(NSString *)k; @end
@interface NSApplication : NSResponder + (NSApplication *)sharedApplication; @property (weak) id delegate; @property (strong) NSMenu *mainMenu; - (void)run; @end
