// Writes .expo/types/router.d.ts (Expo Router typed routes) without starting Metro, so
// `typecheck` checks hrefs the same way on a fresh clone as after `expo start`.
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const typesDir = path.join(root, '.expo/types');
process.env.EXPO_ROUTER_APP_ROOT = path.join(root, 'app');

const modulePath = require.resolve('@expo/router-server/build/typed-routes', {
  paths: [require.resolve('expo-router/package.json', { paths: [root] })],
});
fs.mkdirSync(typesDir, { recursive: true });
require(modulePath).regenerateDeclarations(typesDir);
