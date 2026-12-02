# Frontend (Angular)

- `npm run lint` runs ESLint (flat config in `eslint.config.mjs`, angular-eslint + typescript-eslint); CI runs it before the tests.
- `npm test -- --watch=false --coverage` enforces ≥80% coverage; `npm run test:e2e` (Playwright) requires the stack running locally.
- API errors surface as toast notifications, never silent failures.
