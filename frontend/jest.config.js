/** @type {import('jest').Config} */
module.exports = {
  projects: [
    {
      displayName: "node",
      preset: "ts-jest",
      testEnvironment: "node",
      testMatch: [
        "**/hooks/__tests__/**/*.test.ts",
        "**/app/**/__tests__/**/*.test.tsx",
      ],
      globals: {
        "ts-jest": {
          tsconfig: { esModuleInterop: true, jsx: "react-jsx" },
        },
      },
    },
    {
      displayName: "jsdom",
      preset: "ts-jest",
      testEnvironment: "jest-environment-jsdom",
      testMatch: ["**/components/__tests__/**/*.test.tsx"],
      globals: {
        "ts-jest": {
          tsconfig: { jsx: "react-jsx", esModuleInterop: true },
        },
      },
    },
  ],
};
