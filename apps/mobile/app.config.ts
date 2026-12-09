import type { ConfigContext, ExpoConfig } from 'expo/config';
import permissions from './src/i18n/native/en.json';

type PluginEntry = NonNullable<ExpoConfig['plugins']>[number];

/** OS permission texts, one EN source per permission (ENG-114); `locales` below gives iOS the VI versions. */
const PERMISSION_OPTIONS: Record<string, Record<string, string | false>> = {
  'expo-image-picker': {
    photosPermission: permissions.NSPhotoLibraryUsageDescription,
    cameraPermission: permissions.NSCameraUsageDescription,
    microphonePermission: false,
  },
};

function withPermissionTexts(plugin: PluginEntry): PluginEntry {
  const [name, options] = Array.isArray(plugin)
    ? [plugin[0], plugin[1] as object | undefined]
    : [plugin, undefined];
  const texts = name ? PERMISSION_OPTIONS[name] : undefined;
  return name && texts ? [name, { ...options, ...texts }] : plugin;
}

/**
 * Extends app.json with plugins that need env values and the OS permission texts. Google Sign-In on iOS registers the
 * reversed iOS client id as a URL scheme (`com.googleusercontent.apps.<id>`); Facebook login needs its config plugin.
 */
export default ({ config }: ConfigContext): ExpoConfig => {
  const iosClientId = process.env.EXPO_PUBLIC_GOOGLE_IOS_CLIENT_ID;
  const iosUrlScheme = iosClientId ? iosClientId.split('.').reverse().join('.') : undefined;
  const facebookAppId = process.env.EXPO_PUBLIC_FACEBOOK_APP_ID;
  return {
    ...config,
    name: config.name ?? 'Boilerplate',
    slug: config.slug ?? 'go-ts-boilerplate',
    // getExpoPushTokenAsync needs the EAS project id (NTF-7).
    extra: {
      ...config.extra,
      eas: { ...config.extra?.eas, projectId: process.env.EAS_PROJECT_ID || config.extra?.eas?.projectId },
    },
    locales: { ...config.locales, en: './src/i18n/native/en.json', vi: './src/i18n/native/vi.json' },
    plugins: [
      ...(config.plugins ?? []).map(withPermissionTexts),
      ...(iosUrlScheme
        ? [['@react-native-google-signin/google-signin', { iosUrlScheme }] as [string, unknown]]
        : []),
      // Facebook login (ACC-177): registers `fb<appId>` as a URL scheme and the app id / client token in the native config.
      ...(facebookAppId
        ? [
            [
              'react-native-fbsdk-next',
              {
                appID: facebookAppId,
                clientToken: process.env.EXPO_PUBLIC_FACEBOOK_CLIENT_TOKEN ?? '',
                displayName: 'Boilerplate',
                scheme: `fb${facebookAppId}`,
                isAutoInitEnabled: false,
                autoLogAppEventsEnabled: false,
                advertiserIDCollectionEnabled: false,
              },
            ] as [string, unknown],
          ]
        : []),
    ],
  };
};
