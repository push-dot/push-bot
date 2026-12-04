import { plugin } from 'bun'

plugin({
  name: 'exact native modules for the parity recorder',
  setup(build) {
    build.module('@exact/clipboard', () => ({ exports: { readText: async () => '', writeText: async () => undefined }, loader: 'object' }))
    build.module('@exact/push/expo', () => ({ exports: { getExpoPushTokenAsync: async () => ({ data: '' }) }, loader: 'object' }))
  },
})
