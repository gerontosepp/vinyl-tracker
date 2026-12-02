import { HttpErrorResponse } from '@angular/common/http';

type ApiErrorPayload = {
  message?: string;
  error?: string;
  detail?: string;
};

const readErrorPayloadMessage = (data: unknown): string | null => {
  if (typeof data === 'string' && data.trim()) {
    return data;
  }

  if (!data || typeof data !== 'object') {
    return null;
  }

  const payload = data as ApiErrorPayload;
  return payload.message || payload.error || payload.detail || null;
};

/** Payload aus einem Fehler lesen – unterstützt `HttpErrorResponse` und einfache Fehlerobjekte (`{ error: … }`). */
const readErrorPayload = (error: unknown): unknown => {
  if (error instanceof HttpErrorResponse) {
    return error.error;
  }

  if (error && typeof error === 'object' && 'error' in error) {
    return (error as { error?: unknown }).error;
  }

  return null;
};

export const getErrorMessage = (error: unknown, fallback: string): string => {
  const fromPayload = readErrorPayloadMessage(readErrorPayload(error));
  if (fromPayload) {
    return fromPayload;
  }

  if (error instanceof HttpErrorResponse && error.message && error.message.trim()) {
    return error.message;
  }

  if (error instanceof Error && error.message.trim()) {
    return error.message;
  }

  return fallback;
};

/** HTTP-Status eines Fehlers, `null` wenn keiner vorhanden ist (z. B. Netzwerkfehler). */
export const getErrorStatus = (error: unknown): number | null => {
  if (error instanceof HttpErrorResponse) {
    return error.status;
  }

  if (error && typeof error === 'object' && 'status' in error) {
    const status = (error as { status?: unknown }).status;
    return typeof status === 'number' ? status : null;
  }

  return null;
};

/** `detail`-Text eines ProblemDetail-Payloads (RFC 7807), `null` wenn nicht vorhanden. */
export const getErrorDetail = (error: unknown): string | null => {
  const payload = readErrorPayload(error);
  if (!payload || typeof payload !== 'object') {
    return null;
  }

  const detail = (payload as { detail?: unknown }).detail;
  return typeof detail === 'string' && detail.trim() ? detail : null;
};
