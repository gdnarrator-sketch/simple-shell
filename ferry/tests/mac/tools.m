// Scanners, patterns, numbers and days as text, archives, other programs and sums.
#include <objc/NSObject.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { unsigned long location, length; } NSRange;
@class NSDate, NSData, NSNumber;
@interface NSString : NSObject + (id)stringWithFormat:(NSString *)f, ...; - (const char *)UTF8String; - (BOOL)isEqualToString:(NSString *)s; - (id)initWithData:(NSData *)d encoding:(unsigned long)e; - (NSRange)rangeOfString:(NSString *)s; @end
@interface NSConstantString : NSString @end
@interface NSNumber : NSObject + (id)numberWithDouble:(double)v; + (id)numberWithInt:(int)v; + (id)numberWithBool:(BOOL)v; + (id)numberWithInteger:(long)v; - (double)doubleValue; - (int)intValue; @end
@interface NSArray : NSObject + (id)arrayWithObjects:(const id *)o count:(NSUInteger)n; - (id)objectAtIndexedSubscript:(NSUInteger)i; - (NSUInteger)count; @end
@interface NSDictionary : NSObject + (id)dictionaryWithObjects:(const id *)o forKeys:(const id *)k count:(NSUInteger)n; - (id)objectForKeyedSubscript:(id)k; @end
@interface NSCharacterSet : NSObject + (id)decimalDigitCharacterSet; @end
@interface NSScanner : NSObject + (id)scannerWithString:(NSString *)s; - (BOOL)scanUpToString:(NSString *)s intoString:(NSString **)o; - (BOOL)scanString:(NSString *)s intoString:(NSString **)o; - (BOOL)scanDouble:(double *)o; - (BOOL)scanInteger:(long *)o; - (BOOL)scanHexInt:(unsigned *)o; - (BOOL)isAtEnd; @end
@interface NSTextCheckingResult : NSObject - (NSRange)range; - (NSRange)rangeAtIndex:(NSUInteger)i; @end
@interface NSRegularExpression : NSObject + (id)regularExpressionWithPattern:(NSString *)p options:(NSUInteger)o error:(id *)e; - (NSArray *)matchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r; - (NSString *)stringByReplacingMatchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r withTemplate:(NSString *)t; @end
@interface NSNumberFormatter : NSObject - (void)setNumberStyle:(NSUInteger)s; - (NSString *)stringFromNumber:(NSNumber *)n; - (void)setMaximumFractionDigits:(NSUInteger)n; @end
@interface NSDateComponents : NSObject @property long year, month, day, hour, minute, weekday; @end
@interface NSCalendar : NSObject + (id)currentCalendar; - (NSDate *)dateFromComponents:(NSDateComponents *)c; - (NSDateComponents *)components:(NSUInteger)u fromDate:(NSDate *)d; - (NSDate *)dateByAddingComponents:(NSDateComponents *)c toDate:(NSDate *)d options:(NSUInteger)o; - (NSDateComponents *)components:(NSUInteger)u fromDate:(NSDate *)a toDate:(NSDate *)b options:(NSUInteger)o; @end
@interface NSCoder : NSObject - (void)encodeObject:(id)o forKey:(NSString *)k; - (void)encodeInteger:(long)n forKey:(NSString *)k; - (id)decodeObjectForKey:(NSString *)k; - (long)decodeIntegerForKey:(NSString *)k; @end
@interface NSKeyedArchiver : NSCoder + (NSData *)archivedDataWithRootObject:(id)o; @end
@interface NSKeyedUnarchiver : NSCoder + (id)unarchiveObjectWithData:(NSData *)d; @end
@interface NSFileHandle : NSObject - (NSData *)readDataToEndOfFile; @end
@interface NSPipe : NSObject + (id)pipe; - (NSFileHandle *)fileHandleForReading; @end
@interface NSTask : NSObject @property (copy) NSString *launchPath; @property (copy) NSArray *arguments; @property (strong) id standardOutput; - (void)launch; - (void)waitUntilExit; - (int)terminationStatus; @end
@interface Boat : NSObject @property (strong) NSString *name; @property long masts; @property (strong) NSArray *crew; @end
@implementation Boat - (void)encodeWithCoder:(NSCoder *)c { [c encodeObject:self.name forKey:@"name"]; [c encodeInteger:self.masts forKey:@"masts"]; [c encodeObject:self.crew forKey:@"crew"]; }
- (id)initWithCoder:(NSCoder *)c { if ((self = [super init])) { self.name = [c decodeObjectForKey:@"name"]; self.masts = [c decodeIntegerForKey:@"masts"]; self.crew = [c decodeObjectForKey:@"crew"]; } return self; } @end
unsigned char *CC_SHA1(const void *d, unsigned n, unsigned char *o);
#define ok(x) printf("%s %s\n", (x) ? "ok  " : "FAIL", #x)
static int is(NSString *a, const char *b) { int s = a && !strcmp([a UTF8String], b); if (!s) printf("     it is “%s”\n", a ? [a UTF8String] : "nothing"); return s; }
int main(int argc, char **argv) { @autoreleasepool {
    if (argc > 1) { printf("child says %s", argv[1]); return 7; }
    NSString *s = 0; double v = 0; long n = 0; unsigned h = 0; NSScanner *q = [NSScanner scannerWithString:@"width: 12.5 px, 42 0xFF"];
    ok([q scanUpToString:@":" intoString:&s] && is(s, "width")); ok([q scanString:@":" intoString:0]); ok([q scanDouble:&v] && v == 12.5); [q scanString:@"px," intoString:0]; ok([q scanInteger:&n] && n == 42); ok([q scanHexInt:&h] && h == 255); ok([q isAtEnd]);
    NSRegularExpression *r = [NSRegularExpression regularExpressionWithPattern:@"(\\w+)@(\\w+)\\.org" options:1 error:0]; NSString *t = @"Grüße an ada@boats.org und TOM@sea.ORG."; NSRange all = {0, 40};
    NSArray *m = [r matchesInString:t options:0 range:all]; ok(m.count == 2); NSRange g = [m[0] rangeAtIndex:2]; ok(g.location == 13 && g.length == 5); ok(is([r stringByReplacingMatchesInString:t options:0 range:all withTemplate:@"$2/$1"], "Grüße an boats/ada und sea/TOM."));
    NSNumberFormatter *f = [NSNumberFormatter new]; [f setNumberStyle:1]; ok(is([f stringFromNumber:@1234567.891], "1,234,567.891")); [f setMaximumFractionDigits:0]; ok(is([f stringFromNumber:@-1234.6], "-1,235")); [f setNumberStyle:3]; ok(is([f stringFromNumber:@0.5], "50%"));
    NSCalendar *c = [NSCalendar currentCalendar]; NSDateComponents *p = [NSDateComponents new]; p.year = 2027; p.month = 1; p.day = 31; p.hour = 12; NSDate *d = [c dateFromComponents:p];
    NSDateComponents *w = [c components:4 | 8 | 16 | 32 | 512 fromDate:d]; ok(w.year == 2027 && w.month == 1 && w.day == 31 && w.hour == 12 && w.weekday == 1);
    NSDateComponents *one = [NSDateComponents new]; one.month = 1; NSDate *e = [c dateByAddingComponents:one toDate:d options:0]; w = [c components:8 | 16 fromDate:e]; ok(w.month == 2 && w.day == 28); w = [c components:16 fromDate:d toDate:e options:0]; ok(w.day == 28);
    Boat *b = [Boat new]; b.name = @"Möwe"; b.masts = 3; b.crew = @[@"Ada", @2.5, @{@"cook": @"Tom"}]; Boat *k = [NSKeyedUnarchiver unarchiveObjectWithData:[NSKeyedArchiver archivedDataWithRootObject:b]];
    ok(k != b && is(k.name, "Möwe") && k.masts == 3 && k.crew.count == 3 && [k.crew[1] doubleValue] == 2.5 && is(k.crew[2][@"cook"], "Tom"));
    NSTask *x = [NSTask new]; NSPipe *o = [NSPipe pipe]; x.launchPath = [NSString stringWithFormat:@"%s", argv[0]]; x.arguments = @[@"hello"]; x.standardOutput = o; [x launch]; NSData *out = [[o fileHandleForReading] readDataToEndOfFile]; [x waitUntilExit];
    ok(is([[NSString alloc] initWithData:out encoding:4], "child says hello")); ok([x terminationStatus] == 7);
    unsigned char z[20]; CC_SHA1("abc", 3, z); ok(z[0] == 0xa9 && z[19] == 0x9d);
  } return 0; }
