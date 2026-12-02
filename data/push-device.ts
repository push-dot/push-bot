// The seam for push registration (plan M8, after iOS is verified): permission prompt, APNs token,
// POST/DELETE of the device on push-be (#488, app: push-bot). Nothing implements it yet; a tap's payload
// already routes through domain/routing.ts pushDestination.
export type PushPermission = 'granted' | 'denied' | 'undetermined'

export type PushDevicePorts = {
  permission: () => Promise<PushPermission>
  request: () => Promise<PushPermission>
  token: () => Promise<string | null>
  register: (token: string, platform: 'ios') => Promise<void>
  remove: (token: string) => Promise<void>
}
