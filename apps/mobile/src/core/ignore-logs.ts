import { LogBox } from 'react-native';

// Third-party warnings that fire on every launch. LogBox checks the list when a warning is logged, so this
// module runs from `index.ts` before expo-router loads the app: NativeWind's css-interop reads
// `ImageBackground` from react-native at import time, and the dev toast it raises covers the tab bar.
LogBox.ignoreLogs(['ImageBackground is deprecated']);
