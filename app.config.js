module.exports = {
  name: "Push Bot",
  slug: "push-bot",
  owner: "cyjoon",
  version: process.env.EXACT_VERSION || "1.0.0",
  ios: {
    bundleIdentifier: "app.push.bot",
    infoPlist: { ITSAppUsesNonExemptEncryption: false },
  },
  extra: { eas: { projectId: "82ebdded-fb2d-4e56-9c1f-ada90e33244b" } },
};
