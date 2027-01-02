// What a program for the Mac expects of objects and Foundation. Built with zig, without any of Apple's files.
#include <stdio.h>
#include <dispatch/dispatch.h>
#include <objc/NSObject.h>
typedef struct { NSUInteger location, length; } NSRange;
@class NSString, NSArray, NSDictionary, NSNumber;
@interface NSObject (More) - (void)setValue:(id)v forKey:(NSString *)k; - (id)valueForKey:(NSString *)k; - (void)addObserver:(id)o forKeyPath:(NSString *)k options:(NSUInteger)f context:(void *)c; @end
@interface NSString : NSObject + (id)stringWithFormat:(NSString *)f, ...; - (NSUInteger)length; - (const char *)UTF8String; - (NSString *)uppercaseString; - (NSArray *)componentsSeparatedByString:(NSString *)s; - (NSRange)rangeOfString:(NSString *)s; - (NSString *)stringByAppendingString:(NSString *)s; - (double)doubleValue; @end
@interface NSConstantString : NSString @end
@interface NSArray : NSObject + (id)arrayWithObjects:(const id *)o count:(NSUInteger)n; - (NSUInteger)count; - (id)objectAtIndexedSubscript:(NSUInteger)i; - (NSArray *)sortedArrayUsingComparator:(NSInteger (^)(id, id))b; - (NSString *)componentsJoinedByString:(NSString *)s; - (unsigned long)countByEnumeratingWithState:(void *)s objects:(id *)o count:(unsigned long)n; @end
@interface NSMutableArray : NSArray - (void)addObject:(id)o; @end
@interface NSDictionary : NSObject + (id)dictionaryWithObjects:(const id *)o forKeys:(const id *)k count:(NSUInteger)n; - (id)objectForKeyedSubscript:(id)k; - (NSUInteger)count; @end
@interface NSNumber : NSObject + (NSNumber *)numberWithInt:(int)i; + (NSNumber *)numberWithDouble:(double)d; + (NSNumber *)numberWithBool:(BOOL)b; - (NSInteger)compare:(NSNumber *)o; - (int)intValue; - (double)doubleValue; @end
@interface NSData : NSObject - (NSUInteger)length; @end
@interface NSJSONSerialization : NSObject + (id)JSONObjectWithData:(NSData *)d options:(NSUInteger)o error:(id *)e; + (NSData *)dataWithJSONObject:(id)d options:(NSUInteger)o error:(id *)e; @end
@interface NSString (More) - (NSData *)dataUsingEncoding:(NSUInteger)e; - (NSString *)shout; - (id)initWithData:(NSData *)d encoding:(NSUInteger)e; @end
@interface NSThread : NSObject + (BOOL)isMainThread; @end
@interface NSRunLoop : NSObject + (NSRunLoop *)currentRunLoop; - (void)runUntilDate:(id)d; @end
@interface NSDate : NSObject + (id)dateWithTimeIntervalSinceNow:(double)t; @end
@interface NSTimer : NSObject + (id)scheduledTimerWithTimeInterval:(double)t repeats:(BOOL)r block:(void (^)(NSTimer *))b; - (void)invalidate; @end
@implementation NSString (Shout) - (NSString *)shout { return [[self uppercaseString] stringByAppendingString:@"!"]; } @end
@protocol Speaks - (NSString *)speak; @end
@interface Animal : NSObject <Speaks> { int legs; } @property (copy) NSString *name; @property double weight; @property (weak) id friend_; - (id)initWithName:(NSString *)n; - (int)legs; @end
static int gone = 0, started = 0;
@implementation Animal + (void)initialize { if (self == [Animal class]) started++; } - (id)initWithName:(NSString *)n { if ((self = [super init])) { _name = [n copy]; legs = 4; } return self; } - (int)legs { return legs; } - (NSString *)speak { return @"..."; } - (void)dealloc { gone++; } - (NSString *)description { return [NSString stringWithFormat:@"%@ (%d, %.1f)", _name, legs, _weight]; } @end
@interface Dog : Animal @end
@implementation Dog { int tail; } - (NSString *)speak { tail++; return [NSString stringWithFormat:@"Woof %@ %@ %d", [super speak], self.name, tail]; } @end
@interface Watch : NSObject { @public int seen; } @end
@implementation Watch - (void)observeValueForKeyPath:(NSString *)k ofObject:(id)o change:(NSDictionary *)c context:(void *)x { seen++; printf("seen %s = %s\n", [k UTF8String], [[c[@"new"] description] UTF8String]); } @end
#define ok(x) printf("%s %s\n", (x) ? "ok  " : "FAIL", #x)
int main(void) { @autoreleasepool {
    Dog *d = [[Dog alloc] initWithName:@"Rex"]; d.weight = 12.5;
    printf("%s / %s / %s\n", [[d speak] UTF8String], [[d description] UTF8String], [[@"hé" shout] UTF8String]);
    ok(started == 1); ok([d respondsToSelector:@selector(speak)]); ok(![d respondsToSelector:@selector(fly)]); ok([d legs] == 4);
    @autoreleasepool { Animal *cat = [[Animal alloc] initWithName:@"Tom"]; d.friend_ = cat; ok(d.friend_ == cat); } ok(gone == 1); ok(d.friend_ == nil);
    NSArray *a = @[@3, @1, @2.5]; __block int calls = 0;
    a = [a sortedArrayUsingComparator:^NSInteger(id x, id y) { calls++; return [x compare:y]; }]; printf("%s\n", [[a componentsJoinedByString:@" < "] UTF8String]); ok(calls > 1);
    double sum = 0; for (NSNumber *n in a) sum += [n doubleValue]; ok(sum == 6.5);
    NSDictionary *m = @{ @"one": @1, @"list": a, @"yes": @YES }; ok([m[@"one"] intValue] == 1);
    NSString *j = [[NSString alloc] initWithData:[NSJSONSerialization dataWithJSONObject:m options:0 error:0] encoding:4]; printf("%s\n", [j UTF8String]);
    id back = [NSJSONSerialization JSONObjectWithData:[j dataUsingEncoding:4] options:0 error:0]; ok([back isEqual:m]);
    ok([@"a,b,c" componentsSeparatedByString:@","].count == 3); NSRange r = [@"hello world" rangeOfString:@"wor"]; ok(r.location == 6 && r.length == 3);
    Watch *w = [Watch new]; [d addObserver:w forKeyPath:@"weight" options:1 context:0]; d.weight = 30; [d setValue:@31 forKey:@"weight"]; ok(w->seen == 2); ok([[d valueForKey:@"weight"] doubleValue] == 31);
    dispatch_queue_t q = dispatch_queue_create("q", 0); __block int n = 0; dispatch_group_t g = dispatch_group_create();
    for (int i = 0; i < 1000; i++) dispatch_group_async(g, q, ^{ n++; }); dispatch_group_wait(g, DISPATCH_TIME_FOREVER); ok(n == 1000);
    __block int big = 0; dispatch_apply(10, dispatch_get_global_queue(0, 0), ^(size_t i) { __sync_fetch_and_add(&big, (int)i); }); ok(big == 45);
    __block BOOL onmain = 0; dispatch_async(q, ^{ dispatch_async(dispatch_get_main_queue(), ^{ onmain = [NSThread isMainThread]; }); }); __block int ticks = 0; [NSTimer scheduledTimerWithTimeInterval:0.02 repeats:1 block:^(NSTimer *t) { if (++ticks == 3) [t invalidate]; }];
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.3]]; ok(onmain); ok(ticks == 3);
    static dispatch_once_t once; for (int i = 0; i < 3; i++) dispatch_once(&once, ^{ n = -1; }); ok(n == -1);
  } printf("gone %d\n", gone); return 0; }
