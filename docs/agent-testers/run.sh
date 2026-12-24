#!/usr/bin/env bash
# Starts the AI tester run for push-bot on the public repo push-dot/push-bot-agent-testers.
# Needs the secrets in secrets.env.example set there first (BUILD_ARGS = the agent-testers EAS build URL).
# Usage: bash docs/agent-testers/run.sh [personas]   (default: jiwoo,seojun,youngsook)
set -euo pipefail
REPO=push-dot/push-bot-agent-testers
PERSONAS=${1:-jiwoo,seojun,youngsook}

# The build URL stays in the BUILD_ARGS secret; the command only names it.
gh workflow run agent-testers.yml -R "$REPO" \
  -f android_personas=none -f web_personas=none -f ios_personas="$PERSONAS" \
  -f app_dir=. -f app_id=app.push.bot -f framework=native \
  -f ios_build='curl -fsSL "$BUILD_ARGS_SECRET" -o qa.tgz && mkdir -p qa && tar xzf qa.tgz -C qa' \
  -f ios_app_path='qa/Push Bot.app' \
  -f brief=briefs/push-bot.md \
  -f model=anthropic/claude-haiku-5.5 -f llm_base_url=https://openrouter.ai/api

echo "Started. Watch: gh run list -R $REPO --workflow agent-testers.yml -L 1"
