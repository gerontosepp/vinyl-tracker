import { HttpErrorResponse } from '@angular/common/http';
import { getErrorDetail, getErrorMessage, getErrorStatus } from './error';

describe('Error Utils', () => {
  it('should return fallback message for unknown error types', () => {
    expect(getErrorMessage(null, 'Fallback')).toBe('Fallback');
    expect(getErrorMessage('some string', 'Fallback')).toBe('Fallback');
  });

  it('should return message from Error instance', () => {
    const err = new Error('Custom error message');
    expect(getErrorMessage(err, 'Fallback')).toBe('Custom error message');
  });

  it('should return message from HttpErrorResponse error payload', () => {
    const errorResponse = new HttpErrorResponse({
      error: { message: 'Api message' }
    });
    expect(getErrorMessage(errorResponse, 'Fallback')).toBe('Api message');
  });

  it('should return error field from HttpErrorResponse error payload', () => {
    const errorResponse = new HttpErrorResponse({
      error: { error: 'Api error' }
    });
    expect(getErrorMessage(errorResponse, 'Fallback')).toBe('Api error');
  });

  it('should return detail field from HttpErrorResponse error payload', () => {
    const errorResponse = new HttpErrorResponse({
      error: { detail: 'Api detail' }
    });
    expect(getErrorMessage(errorResponse, 'Fallback')).toBe('Api detail');
  });

  it('should return raw string from HttpErrorResponse error if it is a string', () => {
    const errorResponse = new HttpErrorResponse({
      error: 'Raw string error'
    });
    expect(getErrorMessage(errorResponse, 'Fallback')).toBe('Raw string error');
  });

  it('should return message from HttpErrorResponse if error payload lacks message', () => {
    const errorResponse = new HttpErrorResponse({});
    Object.defineProperty(errorResponse, 'message', {
      value: 'HTTP failure response'
    });
    expect(getErrorMessage(errorResponse, 'Fallback')).toBe('HTTP failure response');
  });

  describe('getErrorStatus', () => {
    it('should return the HTTP status of an HttpErrorResponse', () => {
      const errorResponse = new HttpErrorResponse({ status: 429 });
      expect(getErrorStatus(errorResponse)).toBe(429);
    });

    it('should return null for non-HTTP errors', () => {
      expect(getErrorStatus(new Error('boom'))).toBeNull();
      expect(getErrorStatus('nope')).toBeNull();
      expect(getErrorStatus(undefined)).toBeNull();
    });

    it('should read the status of plain error objects', () => {
      expect(getErrorStatus({ status: 429 })).toBe(429);
      expect(getErrorStatus({ status: 'nope' })).toBeNull();
    });
  });

  describe('getErrorDetail', () => {
    it('should return the detail of a ProblemDetail payload', () => {
      const errorResponse = new HttpErrorResponse({ error: { detail: 'Api detail' } });
      expect(getErrorDetail(errorResponse)).toBe('Api detail');
    });

    it('should return null without a detail field', () => {
      const errorResponse = new HttpErrorResponse({ error: { message: 'nur message' } });
      expect(getErrorDetail(errorResponse)).toBeNull();
    });

    it('should return null for non-object payloads and non-HTTP errors', () => {
      const errorResponse = new HttpErrorResponse({ error: 'raw string' });
      expect(getErrorDetail(errorResponse)).toBeNull();
      expect(getErrorDetail(new Error('boom'))).toBeNull();
    });

    it('should read the detail of plain error objects', () => {
      expect(getErrorDetail({ error: { detail: 'Einfaches Objekt' } })).toBe('Einfaches Objekt');
    });
  });
});
