import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// Only `npm run test:coverage` uses Vitest: `bun test` does not measure branches
// or statements, which tools/check-coverage.mjs requires. bunfig.toml holds the
// same options for `bun test`.
export default defineConfig({
  plugins: [react()],
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    exclude: [
      "**/node_modules/**",
      "**/dist/**",
      "**/.git/**",
      "**/coverage/**",
      "e2e/**",
      "playwright-report/**",
      "test-results/**",
      // Node's built-in test runner owns standalone policy fixtures in tools/.
      "tools/**/*.test.mjs",
    ],
    coverage: {
      provider: "v8",
      reporter: ["text", "json-summary"],
      include: ["src/**/*.{ts,tsx}"],
      exclude: ["src/**/*.test.{ts,tsx}", "src/test/**", "src/main.tsx"],
      thresholds: {
        statements: 80,
        branches: 75,
        functions: 75,
        lines: 80,
      },
    },
  },
});
