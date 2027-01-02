// Fetching from the web: in one go, in pieces, as a file, and what goes wrong. The address of a test server is handed over.
#include <objc/NSObject.h>
#include <dispatch/dispatch.h>
#include <stdio.h>
#include <string.h>
@class NSURL, NSData, NSError, NSURLSession, NSURLSessionTask;
@interface NSString : NSObject + (id)stringWithFormat:(NSString *)f, ...; - (const char *)UTF8String; - (id)initWithData:(NSData *)d encoding:(unsigned long)e; - (NSData *)dataUsingEncoding:(unsigned long)e; + (id)stringWithContentsOfURL:(NSURL *)u encoding:(unsigned long)e error:(id *)x; @end
@interface NSConstantString : NSString @end
@interface NSURL : NSObject + (id)URLWithString:(NSString *)s; @end
@interface NSData : NSObject - (unsigned long)length; @end
@interface NSError : NSObject - (long)code; @end
@interface NSHTTPURLResponse : NSObject - (long)statusCode; - (NSString *)MIMEType; - (long long)expectedContentLength; @end
@interface NSMutableURLRequest : NSObject + (id)requestWithURL:(NSURL *)u; - (void)setHTTPMethod:(NSString *)m; - (void)setHTTPBody:(NSData *)d; - (void)setValue:(NSString *)v forHTTPHeaderField:(NSString *)k; @end
@interface NSURLSessionConfiguration : NSObject + (id)defaultSessionConfiguration; @end
@interface NSURLSessionTask : NSObject - (void)resume; - (void)cancel; @end
@interface NSURLSession : NSObject + (id)sharedSession; + (id)sessionWithConfiguration:(id)c delegate:(id)d delegateQueue:(id)q; - (NSURLSessionTask *)dataTaskWithURL:(NSURL *)u completionHandler:(void (^)(NSData *, NSHTTPURLResponse *, NSError *))b; - (NSURLSessionTask *)dataTaskWithRequest:(id)r completionHandler:(void (^)(NSData *, NSHTTPURLResponse *, NSError *))b; - (NSURLSessionTask *)dataTaskWithURL:(NSURL *)u; - (NSURLSessionTask *)downloadTaskWithURL:(NSURL *)u completionHandler:(void (^)(NSURL *, NSHTTPURLResponse *, NSError *))b; @end
#define ok(x) printf("%s %s\n", (x) ? "ok  " : "FAIL", #x)
static dispatch_semaphore_t s;
@interface Ear : NSObject { @public int heads, pieces; unsigned long got; long err; } @end
@implementation Ear
- (void)URLSession:(id)a dataTask:(id)t didReceiveResponse:(id)r completionHandler:(void (^)(long))h { heads++; h(1); }
- (void)URLSession:(id)a dataTask:(id)t didReceiveData:(NSData *)d { pieces++; got += [d length]; }
- (void)URLSession:(id)a task:(id)t didCompleteWithError:(NSError *)e { err = [e code]; dispatch_semaphore_signal(s); } @end
int main(int c, char **v) { @autoreleasepool {
    s = dispatch_semaphore_create(0); NSURL *(^at)(const char *) = ^(const char *p) { return (NSURL *)[NSURL URLWithString:[NSString stringWithFormat:@"%s%s", v[1], p]]; }; NSURLSession *n = [NSURLSession sharedSession];
    __block long code = 0, err = 0; __block NSString *t = 0;
    [[n dataTaskWithURL:at("/hello") completionHandler:^(NSData *d, NSHTTPURLResponse *r, NSError *e) { code = [r statusCode]; err = [e code]; t = [[NSString alloc] initWithData:d encoding:4]; dispatch_semaphore_signal(s); }] resume]; dispatch_semaphore_wait(s, DISPATCH_TIME_FOREVER);
    ok(code == 200 && err == 0 && !strcmp([t UTF8String], "hello from here"));
    NSMutableURLRequest *q = [NSMutableURLRequest requestWithURL:at("/echo")]; [q setHTTPMethod:@"POST"]; [q setHTTPBody:[@"boats" dataUsingEncoding:4]]; [q setValue:@"blue" forHTTPHeaderField:@"X-Color"];
    [[n dataTaskWithRequest:q completionHandler:^(NSData *d, NSHTTPURLResponse *r, NSError *e) { code = [r statusCode]; t = [[NSString alloc] initWithData:d encoding:4]; dispatch_semaphore_signal(s); }] resume]; dispatch_semaphore_wait(s, DISPATCH_TIME_FOREVER); ok(code == 201 && !strcmp([t UTF8String], "POST blue boats"));
    Ear *e = [Ear new]; [[[NSURLSession sessionWithConfiguration:[NSURLSessionConfiguration defaultSessionConfiguration] delegate:e delegateQueue:0] dataTaskWithURL:at("/big")] resume]; dispatch_semaphore_wait(s, DISPATCH_TIME_FOREVER); ok(e->heads == 1 && e->pieces > 1 && e->got == 300000 && e->err == 0);
    [[n downloadTaskWithURL:at("/hello") completionHandler:^(NSURL *u, NSHTTPURLResponse *r, NSError *x) { t = [NSString stringWithContentsOfURL:u encoding:4 error:0]; dispatch_semaphore_signal(s); }] resume]; dispatch_semaphore_wait(s, DISPATCH_TIME_FOREVER); ok(!strcmp([t UTF8String], "hello from here"));
    [[n dataTaskWithURL:[NSURL URLWithString:@"http://127.0.0.1:9/"] completionHandler:^(NSData *d, NSHTTPURLResponse *r, NSError *x) { code = [x code]; ok(d == 0); dispatch_semaphore_signal(s); }] resume]; dispatch_semaphore_wait(s, DISPATCH_TIME_FOREVER); ok(code == -1004);
  } return 0; }
