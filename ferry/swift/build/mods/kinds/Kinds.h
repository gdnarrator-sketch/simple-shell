#import <Foundation/Foundation.h>
NS_ASSUME_NONNULL_BEGIN
@interface UTType : NSObject
+ (nullable UTType *)typeWithIdentifier:(NSString *)identifier NS_SWIFT_NAME(named(_:));
+ (nullable UTType *)typeWithFilenameExtension:(NSString *)e NS_SWIFT_NAME(ending(_:));
+ (nullable UTType *)typeWithMIMEType:(NSString *)m NS_SWIFT_NAME(mime(_:));
@property (readonly) NSString *identifier;
@property (readonly, nullable) NSString *preferredFilenameExtension;
@property (readonly, nullable) NSString *preferredMIMEType;
- (BOOL)conformsToType:(UTType *)t NS_SWIFT_NAME(isA(_:));
@end
NS_ASSUME_NONNULL_END
