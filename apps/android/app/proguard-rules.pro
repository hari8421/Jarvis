# Keep the wire models and their kotlinx.serialization generated serializers.
-keepattributes *Annotation*, InnerClasses, Signature
-keep class com.jarvis.companion.api.** { *; }
-dontwarn kotlinx.serialization.**
