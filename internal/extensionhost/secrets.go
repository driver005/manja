package extensionhost

import (
	"context"
	"crypto/aes"
	"crypto/cipher"
	"crypto/rand"
	"errors"
	"fmt"
	"io"
)

var ErrSecretStoreUnavailable = errors.New("extension secret storage is not configured; set MANJA_SECRET_KEY")

func (h *Host) PutSecret(ctx context.Context, workspaceID, extensionID, key string, value []byte) error {
	gcm, err := h.secretAEAD()
	if err != nil {
		return err
	}
	nonce := make([]byte, gcm.NonceSize())
	if _, err := io.ReadFull(rand.Reader, nonce); err != nil {
		return fmt.Errorf("generate secret nonce: %w", err)
	}
	ciphertext := gcm.Seal(nil, nonce, value, secretAAD(workspaceID, extensionID, key))
	return h.store.PutExtensionSecret(ctx, workspaceID, extensionID, key, nonce, ciphertext)
}

func (h *Host) GetSecret(ctx context.Context, workspaceID, extensionID, key string) ([]byte, bool, error) {
	gcm, err := h.secretAEAD()
	if err != nil {
		return nil, false, err
	}
	nonce, ciphertext, found, err := h.store.GetExtensionSecret(ctx, workspaceID, extensionID, key)
	if err != nil || !found {
		return nil, found, err
	}
	plaintext, err := gcm.Open(nil, nonce, ciphertext, secretAAD(workspaceID, extensionID, key))
	if err != nil {
		return nil, false, fmt.Errorf("decrypt extension secret: %w", err)
	}
	return plaintext, true, nil
}

func (h *Host) DeleteSecret(ctx context.Context, workspaceID, extensionID, key string) error {
	return h.store.DeleteExtensionSecret(ctx, workspaceID, extensionID, key)
}

func secretAAD(workspaceID, extensionID, key string) []byte {
	return []byte(workspaceID + "\x00" + extensionID + "\x00" + key)
}

func (h *Host) secretAEAD() (cipher.AEAD, error) {
	if len(h.secretKey) == 0 {
		return nil, ErrSecretStoreUnavailable
	}
	block, err := aes.NewCipher(h.secretKey)
	if err != nil {
		return nil, err
	}
	return cipher.NewGCM(block)
}
