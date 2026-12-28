# Android 运行时依赖

本清单记录演示应用 `:app:releaseRuntimeClasspath` 的 75 个外部组件，含平台约束与传递依赖。每个坐标都链接到核对过的 POM。表中的数量与最终安装包包含的文件数可能不同。自定义应用请以自己的发布配置为准。

74 份 POM 直接声明 Apache-2.0。`listenablefuture:1.0` 继承自 [guava-parent:26.0-android](https://repo.maven.apache.org/maven2/com/google/guava/guava-parent/26.0-android/guava-parent-26.0-android.pom)。Gradle 插件、包装器、JDK、SDK、NDK 及 Rust 依赖另行处理，见[上游依赖和分发](LICENSING.md)。

按[平台说明](PLATFORMS.md)配置 Android SDK 和 JDK 后，在仓库根目录执行以下命令。第一条命令显示选择每个版本的原因。第二条比对本表与解析后的坐标。新增或升级依赖时，打开相应 POM 和父 POM，检查 AAR、JAR 和随附资源里的许可与署名，再更新此表。

```sh
cd native/android
./gradlew :app:dependencies --configuration releaseRuntimeClasspath
./gradlew -I ../../scripts/android-licenses.gradle :app:checkRuntimeLicenses
```

| 组件及 POM | 许可声明 |
|---|---|
| [`androidx.activity:activity-compose:1.9.3`](https://dl.google.com/dl/android/maven2/androidx/activity/activity-compose/1.9.3/activity-compose-1.9.3.pom) | Apache-2.0 |
| [`androidx.activity:activity-ktx:1.9.3`](https://dl.google.com/dl/android/maven2/androidx/activity/activity-ktx/1.9.3/activity-ktx-1.9.3.pom) | Apache-2.0 |
| [`androidx.activity:activity:1.9.3`](https://dl.google.com/dl/android/maven2/androidx/activity/activity/1.9.3/activity-1.9.3.pom) | Apache-2.0 |
| [`androidx.annotation:annotation-experimental:1.4.1`](https://dl.google.com/dl/android/maven2/androidx/annotation/annotation-experimental/1.4.1/annotation-experimental-1.4.1.pom) | Apache-2.0 |
| [`androidx.annotation:annotation-jvm:1.8.1`](https://dl.google.com/dl/android/maven2/androidx/annotation/annotation-jvm/1.8.1/annotation-jvm-1.8.1.pom) | Apache-2.0 |
| [`androidx.annotation:annotation:1.8.1`](https://dl.google.com/dl/android/maven2/androidx/annotation/annotation/1.8.1/annotation-1.8.1.pom) | Apache-2.0 |
| [`androidx.arch.core:core-common:2.2.0`](https://dl.google.com/dl/android/maven2/androidx/arch/core/core-common/2.2.0/core-common-2.2.0.pom) | Apache-2.0 |
| [`androidx.arch.core:core-runtime:2.2.0`](https://dl.google.com/dl/android/maven2/androidx/arch/core/core-runtime/2.2.0/core-runtime-2.2.0.pom) | Apache-2.0 |
| [`androidx.autofill:autofill:1.0.0`](https://dl.google.com/dl/android/maven2/androidx/autofill/autofill/1.0.0/autofill-1.0.0.pom) | Apache-2.0 |
| [`androidx.collection:collection-jvm:1.4.4`](https://dl.google.com/dl/android/maven2/androidx/collection/collection-jvm/1.4.4/collection-jvm-1.4.4.pom) | Apache-2.0 |
| [`androidx.collection:collection-ktx:1.4.4`](https://dl.google.com/dl/android/maven2/androidx/collection/collection-ktx/1.4.4/collection-ktx-1.4.4.pom) | Apache-2.0 |
| [`androidx.collection:collection:1.4.4`](https://dl.google.com/dl/android/maven2/androidx/collection/collection/1.4.4/collection-1.4.4.pom) | Apache-2.0 |
| [`androidx.compose.animation:animation-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/animation/animation-android/1.7.6/animation-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.animation:animation-core-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/animation/animation-core-android/1.7.6/animation-core-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.animation:animation-core:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/animation/animation-core/1.7.6/animation-core-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.animation:animation:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/animation/animation/1.7.6/animation-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.foundation:foundation-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/foundation/foundation-android/1.7.6/foundation-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.foundation:foundation-layout-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/foundation/foundation-layout-android/1.7.6/foundation-layout-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.foundation:foundation-layout:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/foundation/foundation-layout/1.7.6/foundation-layout-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.foundation:foundation:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/foundation/foundation/1.7.6/foundation-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.runtime:runtime-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/runtime/runtime-android/1.7.6/runtime-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.runtime:runtime-saveable-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/runtime/runtime-saveable-android/1.7.6/runtime-saveable-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.runtime:runtime-saveable:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/runtime/runtime-saveable/1.7.6/runtime-saveable-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.runtime:runtime:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/runtime/runtime/1.7.6/runtime-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-android/1.7.6/ui-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-geometry-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-geometry-android/1.7.6/ui-geometry-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-geometry:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-geometry/1.7.6/ui-geometry-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-graphics-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-graphics-android/1.7.6/ui-graphics-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-graphics:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-graphics/1.7.6/ui-graphics-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-text-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-text-android/1.7.6/ui-text-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-text:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-text/1.7.6/ui-text-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-unit-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-unit-android/1.7.6/ui-unit-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-unit:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-unit/1.7.6/ui-unit-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-util-android:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-util-android/1.7.6/ui-util-android-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui-util:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-util/1.7.6/ui-util-1.7.6.pom) | Apache-2.0 |
| [`androidx.compose.ui:ui:1.7.6`](https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui/1.7.6/ui-1.7.6.pom) | Apache-2.0 |
| [`androidx.concurrent:concurrent-futures:1.1.0`](https://dl.google.com/dl/android/maven2/androidx/concurrent/concurrent-futures/1.1.0/concurrent-futures-1.1.0.pom) | Apache-2.0 |
| [`androidx.core:core-ktx:1.13.1`](https://dl.google.com/dl/android/maven2/androidx/core/core-ktx/1.13.1/core-ktx-1.13.1.pom) | Apache-2.0 |
| [`androidx.core:core:1.13.1`](https://dl.google.com/dl/android/maven2/androidx/core/core/1.13.1/core-1.13.1.pom) | Apache-2.0 |
| [`androidx.customview:customview-poolingcontainer:1.0.0`](https://dl.google.com/dl/android/maven2/androidx/customview/customview-poolingcontainer/1.0.0/customview-poolingcontainer-1.0.0.pom) | Apache-2.0 |
| [`androidx.emoji2:emoji2:1.3.0`](https://dl.google.com/dl/android/maven2/androidx/emoji2/emoji2/1.3.0/emoji2-1.3.0.pom) | Apache-2.0 |
| [`androidx.graphics:graphics-path:1.0.1`](https://dl.google.com/dl/android/maven2/androidx/graphics/graphics-path/1.0.1/graphics-path-1.0.1.pom) | Apache-2.0 |
| [`androidx.interpolator:interpolator:1.0.0`](https://dl.google.com/dl/android/maven2/androidx/interpolator/interpolator/1.0.0/interpolator-1.0.0.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-common-jvm:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-common-jvm/2.8.7/lifecycle-common-jvm-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-common:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-common/2.8.7/lifecycle-common-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-livedata-core:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-livedata-core/2.8.7/lifecycle-livedata-core-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-process:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-process/2.8.7/lifecycle-process-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-runtime-android:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-runtime-android/2.8.7/lifecycle-runtime-android-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-runtime-compose-android:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-runtime-compose-android/2.8.7/lifecycle-runtime-compose-android-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-runtime-compose:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-runtime-compose/2.8.7/lifecycle-runtime-compose-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-runtime-ktx-android:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-runtime-ktx-android/2.8.7/lifecycle-runtime-ktx-android-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-runtime-ktx:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-runtime-ktx/2.8.7/lifecycle-runtime-ktx-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-runtime:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-runtime/2.8.7/lifecycle-runtime-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-viewmodel-android:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-viewmodel-android/2.8.7/lifecycle-viewmodel-android-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-viewmodel-compose-android:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-viewmodel-compose-android/2.8.7/lifecycle-viewmodel-compose-android-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-viewmodel-compose/2.8.7/lifecycle-viewmodel-compose-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-viewmodel-ktx:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-viewmodel-ktx/2.8.7/lifecycle-viewmodel-ktx-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-viewmodel-savedstate:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-viewmodel-savedstate/2.8.7/lifecycle-viewmodel-savedstate-2.8.7.pom) | Apache-2.0 |
| [`androidx.lifecycle:lifecycle-viewmodel:2.8.7`](https://dl.google.com/dl/android/maven2/androidx/lifecycle/lifecycle-viewmodel/2.8.7/lifecycle-viewmodel-2.8.7.pom) | Apache-2.0 |
| [`androidx.profileinstaller:profileinstaller:1.3.1`](https://dl.google.com/dl/android/maven2/androidx/profileinstaller/profileinstaller/1.3.1/profileinstaller-1.3.1.pom) | Apache-2.0 |
| [`androidx.savedstate:savedstate-ktx:1.2.1`](https://dl.google.com/dl/android/maven2/androidx/savedstate/savedstate-ktx/1.2.1/savedstate-ktx-1.2.1.pom) | Apache-2.0 |
| [`androidx.savedstate:savedstate:1.2.1`](https://dl.google.com/dl/android/maven2/androidx/savedstate/savedstate/1.2.1/savedstate-1.2.1.pom) | Apache-2.0 |
| [`androidx.startup:startup-runtime:1.1.1`](https://dl.google.com/dl/android/maven2/androidx/startup/startup-runtime/1.1.1/startup-runtime-1.1.1.pom) | Apache-2.0 |
| [`androidx.tracing:tracing:1.0.0`](https://dl.google.com/dl/android/maven2/androidx/tracing/tracing/1.0.0/tracing-1.0.0.pom) | Apache-2.0 |
| [`androidx.versionedparcelable:versionedparcelable:1.1.1`](https://dl.google.com/dl/android/maven2/androidx/versionedparcelable/versionedparcelable/1.1.1/versionedparcelable-1.1.1.pom) | Apache-2.0 |
| [`com.google.guava:listenablefuture:1.0`](https://repo.maven.apache.org/maven2/com/google/guava/listenablefuture/1.0/listenablefuture-1.0.pom) | Apache-2.0（父 POM） |
| [`org.jetbrains.kotlin:kotlin-stdlib-common:2.2.10`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/kotlin-stdlib-common/2.2.10/kotlin-stdlib-common-2.2.10.pom) | Apache-2.0 |
| [`org.jetbrains.kotlin:kotlin-stdlib-jdk7:1.8.20`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/kotlin-stdlib-jdk7/1.8.20/kotlin-stdlib-jdk7-1.8.20.pom) | Apache-2.0 |
| [`org.jetbrains.kotlin:kotlin-stdlib-jdk8:1.8.20`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/kotlin-stdlib-jdk8/1.8.20/kotlin-stdlib-jdk8-1.8.20.pom) | Apache-2.0 |
| [`org.jetbrains.kotlin:kotlin-stdlib:2.2.10`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/kotlin-stdlib/2.2.10/kotlin-stdlib-2.2.10.pom) | Apache-2.0 |
| [`org.jetbrains.kotlinx:kotlinx-coroutines-android:1.7.3`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-android/1.7.3/kotlinx-coroutines-android-1.7.3.pom) | Apache-2.0 |
| [`org.jetbrains.kotlinx:kotlinx-coroutines-bom:1.7.3`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-bom/1.7.3/kotlinx-coroutines-bom-1.7.3.pom) | Apache-2.0 |
| [`org.jetbrains.kotlinx:kotlinx-coroutines-core-jvm:1.7.3`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.7.3/kotlinx-coroutines-core-jvm-1.7.3.pom) | Apache-2.0 |
| [`org.jetbrains.kotlinx:kotlinx-coroutines-core:1.7.3`](https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-core/1.7.3/kotlinx-coroutines-core-1.7.3.pom) | Apache-2.0 |
| [`org.jetbrains:annotations:23.0.0`](https://repo.maven.apache.org/maven2/org/jetbrains/annotations/23.0.0/annotations-23.0.0.pom) | Apache-2.0 |
