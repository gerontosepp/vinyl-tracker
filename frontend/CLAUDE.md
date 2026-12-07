# Frontend (Angular)

- `npm run lint` runs ESLint (flat config in `eslint.config.mjs`, angular-eslint + typescript-eslint); CI runs it before the tests.
- `npm test -- --watch=false --coverage` enforces ≥80% coverage; `npm run test:e2e` (Playwright) requires the stack running locally.
- Coverage counts every source file except `src/app/shared/components/barcode-scanner/**`: it wraps the camera-based `html5-qrcode` scanner, which needs a real camera/HTTPS context and is therefore not meaningfully unit-testable in jsdom. The rest of the codebase (features, services, guards, layout) is measured and must stay ≥80% on all four metrics.
- API errors surface as toast notifications, never silent failures.
