package extension

import "context"

// RequestInfo is trusted request metadata injected by the host for extension routes.
type RequestInfo struct {
	WorkspaceID   string
	WorkspaceName string
	UserID        string
	UserName      string
	CSRFToken     string
	Path          string
	Role          string
}

type requestInfoKey struct{}

func WithRequestInfo(ctx context.Context, info RequestInfo) context.Context {
	return context.WithValue(ctx, requestInfoKey{}, info)
}

func RequestInfoFromContext(ctx context.Context) (RequestInfo, bool) {
	info, ok := ctx.Value(requestInfoKey{}).(RequestInfo)
	return info, ok
}
