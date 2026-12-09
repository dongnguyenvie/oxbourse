// Order matters: the LogBox ignore list must be in place before the app's modules load.
import './src/core/ignore-logs';
import 'expo-router/entry';
