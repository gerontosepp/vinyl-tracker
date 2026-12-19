import { TestBed } from '@angular/core/testing';
import { WebAuthnService } from './webauthn.service';

describe('WebAuthnService', () => {
  let service: WebAuthnService;
  const originalPublicKeyCredential = Object.getOwnPropertyDescriptor(
    globalThis,
    'PublicKeyCredential'
  );
  const originalCredentials = Object.getOwnPropertyDescriptor(navigator, 'credentials');

  const setGlobal = (name: string, value: unknown): void => {
    Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
  };

  beforeEach(() => {
    TestBed.configureTestingModule({ providers: [WebAuthnService] });
    service = TestBed.inject(WebAuthnService);
  });

  afterEach(() => {
    if (originalPublicKeyCredential) {
      Object.defineProperty(globalThis, 'PublicKeyCredential', originalPublicKeyCredential);
    } else {
      delete (globalThis as unknown as Record<string, unknown>)['PublicKeyCredential'];
    }
    if (originalCredentials) {
      Object.defineProperty(navigator, 'credentials', originalCredentials);
    } else {
      delete (navigator as unknown as Record<string, unknown>)['credentials'];
    }
  });

  it('reports support based on the browser WebAuthn API', () => {
    setGlobal('PublicKeyCredential', undefined);
    expect(service.isSupported()).toBe(false);

    setGlobal('PublicKeyCredential', function PublicKeyCredential() {});
    expect(service.isSupported()).toBe(true);
  });

  it('delegates registration and authentication to the browser WebAuthn API', async () => {
    setGlobal('PublicKeyCredential', function PublicKeyCredential() {});
    const buffer = (value: number) => new Uint8Array([value]).buffer;
    const credential = {
      id: 'cred',
      rawId: buffer(1),
      type: 'public-key',
      response: {
        clientDataJSON: buffer(2),
        attestationObject: buffer(3),
        authenticatorData: buffer(4),
        signature: buffer(5),
        getTransports: () => ['internal'],
      },
      getClientExtensionResults: () => ({}),
    };
    const credentials = {
      create: vi.fn().mockResolvedValue(credential),
      get: vi.fn().mockResolvedValue(credential),
    };
    Object.defineProperty(navigator, 'credentials', {
      value: credentials,
      configurable: true,
    });

    const registration = await service.register({
      challenge: 'AA',
      rp: { id: 'localhost', name: 'Vinyl Tracker' },
      user: { id: 'AA', name: 'user', displayName: 'user' },
      pubKeyCredParams: [{ type: 'public-key', alg: -7 }],
    });
    expect(credentials.create).toHaveBeenCalled();
    expect(registration).toMatchObject({ id: 'cred', type: 'public-key' });

    const assertion = await service.authenticate({ challenge: 'AA' });
    expect(credentials.get).toHaveBeenCalled();
    expect(assertion).toMatchObject({ id: 'cred', type: 'public-key' });
  });
});
