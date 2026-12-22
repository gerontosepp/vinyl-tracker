import { Injectable } from '@angular/core';
import {
  browserSupportsWebAuthn,
  startAuthentication,
  startRegistration,
  PublicKeyCredentialCreationOptionsJSON,
  PublicKeyCredentialRequestOptionsJSON,
} from '@simplewebauthn/browser';

/**
 * Thin wrapper around the browser WebAuthn API (SimpleWebAuthn) so components and services
 * can be tested by injecting a stub instead of mocking the module.
 */
@Injectable({
  providedIn: 'root',
})
export class WebAuthnService {
  isSupported(): boolean {
    return typeof window !== 'undefined' && browserSupportsWebAuthn();
  }

  authenticate(options: Record<string, unknown>): Promise<unknown> {
    return startAuthentication({
      optionsJSON: options as unknown as PublicKeyCredentialRequestOptionsJSON,
    });
  }

  register(options: Record<string, unknown>): Promise<unknown> {
    return startRegistration({
      optionsJSON: options as unknown as PublicKeyCredentialCreationOptionsJSON,
    });
  }
}
