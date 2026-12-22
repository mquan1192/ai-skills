# Mobile checklist

Numbers are plain numbers of this file, not codes of a rule pack: do not cite them in a review report that expects pack codes. "Source" is a key of the table at the end. "Run" means proved with Flutter 3.50.4 on Linux; every other row was only compared with its source.

## Life cycle

| No | Rule | How to check | Source |
|---|---|---|---|
| 1 | Unsaved input and the current screen survive when the system ends the app. Flutter: a `RestorationMixin` state plus `restorationScopeId` on the app; without that id nothing is kept. React Native: save when `AppState` leaves `active`. | Flutter: `tester.restartAndRestore()` in a widget test. Run: the plain field was lost, the `RestorableInt` came back, and without the scope id the test failed | FL restore-state; RN appstate |
| 2 | Test the right way of ending. Swiping the app out of the recent list also deletes the saved state, on Android and in a debug session on iOS, so it proves nothing. | Android: "Don't keep activities", or stop the process. iOS: go home, then stop it from Xcode | AND saving-states; FL; APL restoring state |
| 3 | Saved state is small: ids and input, not lists or images. Above about 1 MB Android ends the app. Large data goes into the database. | Read what is saved | FL restore-state; APL SceneStorage |

## Offline

| No | Rule | How to check | Source |
|---|---|---|---|
| 4 | The screen reads the local store only; a sync step updates that store. | Start in airplane mode | NIA architecture; FL offline-first |
| 5 | A pending write carries a flag until the server confirms it, and a key that makes a second send harmless. | Cut the network after the send, sync again: one row on the server | flag: FL offline-first; key: general practice |
| 6 | A sync that failed repeats with a growing delay. | Read the retry policy | NIA architecture |
| 7 | A database change ships with a migration. A fallback that drops the tables (Room: `fallbackToDestructiveMigration`) deletes data that was never sent. | Open the new build on an old database | AND room migration |

## Access and secrets

| No | Rule | How to check | Source |
|---|---|---|---|
| 8 | Declare only the permissions the code uses. Libraries add their own: read the merged list and block what is not needed. | Android: the merged manifest. Expo: `android.blockedPermissions` | EXPO permissions; AND manifest |
| 9 | After a second refusal Android does not show the dialog again. Explain the lost feature and offer the system settings. | Refuse twice, then use the feature | AND requesting; RN permissionsandroid |
| 10 | No token in a deep link: another app can claim the same scheme. A login that returns through a link uses PKCE. | Read every route that takes parameters | RN security |
| 11 | `AsyncStorage` is not encrypted. The iOS keychain can keep a value after the app is removed: clear it on the first start if that matters. | Install again, look for the old login | RN security; EXPO securestore |

## Release

| No | Rule | How to check | Source |
|---|---|---|---|
| 12 | An over-the-air update that needs missing native code can crash the app. Expo: the `fingerprint` policy follows native changes; `appVersion` depends on a person who raises it. | Compare the runtime version of the build and of the update | EXPO runtime-versions |
| 13 | Give an update to a small share first, with a way back. | Ask for the rollout plan | EXPO runtime-versions |
| 14 | Store rules: look up the [target API level](https://developer.android.com/google/play/requirements/target-sdk), the [Apple dates](https://developer.apple.com/news/upcoming-requirements/), the privacy manifest (also of libraries), and account deletion inside the app when it can create accounts. | Name the page and the day you read it | AND; APL |

## Flutter

| No | Rule | How to check | Source |
|---|---|---|---|
| 15 | `package:flutter/material.dart` is deprecated in 3.50; `material_ui` holds the same names as other types. A widget from one library does not find the `Material` or the theme of the other. | Search for both imports. Run: "No Material widget found" at run time, while `flutter analyze` gave only a deprecation note | FL breaking-changes |
| 16 | After an `await`, test `mounted` before `setState` and before `context`. The analyzer reports only the `context` case. | Run: `setState` after the screen closed threw, with no warning from `flutter analyze` | run only |
| 17 | A future made inside `build` starts again on each rebuild. Make it in `initState` or in the state library. | Run: 4 calls for 4 builds | run only |
| 18 | `ListView.builder` for long lists. | Run: 17 rows built against 5,000 with a `Column` | run only |

## React Native

| No | Rule | How to check | Source |
|---|---|---|---|
| 19 | From 0.82 only the New Architecture runs, and `newArchEnabled=false` is ignored. | Check that each native library supports it | RN blog 0.82 |
| 20 | Expo Go holds a fixed set of native code. Any other native library needs a development build. | Read the library's install page | EXPO using-libraries |
| 21 | `SafeAreaView` of React Native is deprecated from 0.81; use `react-native-safe-area-context`. | Search the imports | RN blog 0.81 |

## Android (Compose)

| No | Rule | How to check | Source |
|---|---|---|---|
| 22 | `remember` is lost on rotation and when the process ends: `rememberSaveable` for screen state, `SavedStateHandle` in a `ViewModel`. | Rows 1 and 2 | AND state-saving |
| 23 | A `mutableListOf()` in state does not update the screen. Keep an immutable list in a `mutableStateOf` and replace it. | Add an item, look at the screen | AND state |
| 24 | Collect a flow with `collectAsStateWithLifecycle()`. | Search for `collectAsState(` | AND state; NIA |
| 25 | `LaunchedEffect(true)` keeps the first lambda it saw: use `rememberUpdatedState`, or make the value a key. | Read the keys of each effect | AND side-effects |
| 26 | With target API 36 there is no way out of edge-to-edge, and large screens ignore a locked orientation. | Test with a tablet size and gesture navigation | AND android-16 |

## iOS (SwiftUI, UIKit)

| No | Rule | How to check | Source |
|---|---|---|---|
| 27 | An app built with the iOS 27 SDK does not start without the scene life cycle. This includes old Flutter and React Native projects. | `UIApplicationSceneManifest` in `Info.plist` | APL scene life cycle; FL; RN blog 0.88 |
| 28 | An `@Observable` model (from iOS 17) is held with `@State` and passed with `.environment`; an `ObservableObject` with `@StateObject`. Move one type at a time. | Read the declaration of each model | APL Observable migration |
| 29 | Load data in `.task`: it is cancelled when the view goes away. A cancelled load is not an error to show. | Leave the screen while it loads | APL task; the second part is general practice |
| 30 | `@SceneStorage` is for small state and never for secrets; the system does not say when it writes. | Read what is stored | APL SceneStorage |
| 31 | A reused table cell keeps old content: set every field each time in `cellForRowAt`. | Scroll fast through rows with and without an image | APL prepareForReuse |

## Sources

All read on 2026-12-22; the sentences here are our own.

| Key | Source | Licence | Read at |
|---|---|---|---|
| FL | [flutter/website](https://github.com/flutter/website) | CC BY 3.0 | 7fbaca9 |
| RN | [react-native-website](https://github.com/facebook/react-native-website) | CC BY 4.0 | ac0d80a |
| EXPO | [expo docs](https://github.com/expo/expo/tree/main/docs) | MIT | ca93f6f |
| NIA | [nowinandroid](https://github.com/android/nowinandroid) | Apache-2.0 | 2982e63 |
| AND | [developer.android.com](https://developer.android.com) | CC BY 4.0 | web page |
| APL | [developer.apple.com](https://developer.apple.com/documentation) | Apple terms, ideas only | web page |
