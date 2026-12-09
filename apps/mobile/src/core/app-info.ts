import { DevicePlatform } from '@repo/core';
import * as Application from 'expo-application';
import Constants from 'expo-constants';
import { Platform } from 'react-native';
import { APP_ID } from './brand';

/** ENG-154: the one place that reads the installed app's version, build and platform. */

/** Store version the server compares against `minVersion` / `recommendedVersion` (APP-24). */
export const appVersion = Application.nativeApplicationVersion ?? Constants.expoConfig?.version ?? '0.0.0';
/** Null where the runtime has no native build (Expo Go on some platforms, web). */
export const appBuild = Application.nativeBuildVersion;

/** ENG-1: app version + build; matches the release the Sentry Expo plugin uploads source maps for. */
export const appRelease = `${Application.applicationId ?? APP_ID}@${appVersion}+${appBuild ?? '0'}`;

/** The API's `DevicePlatform`; lower-case it where a header or an analytics property wants that. */
export const platform: DevicePlatform.IOS | DevicePlatform.ANDROID =
  Platform.OS === 'android' ? DevicePlatform.ANDROID : DevicePlatform.IOS;
