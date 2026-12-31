package extensionhost

import (
	"context"
	"fmt"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

func platformNoteToExtension(note store.Note) extension.NoteRecord {
	return extension.NoteRecord{
		ID:            note.ID,
		Body:          note.Body,
		AuthorID:      note.AuthorID,
		AuthorName:    note.AuthorName,
		CompanyID:     note.CompanyID,
		PersonID:      note.PersonID,
		OpportunityID: note.OpportunityID,
		CreatedAt:     note.CreatedAt,
	}
}

func platformTaskToExtension(task store.Task) extension.TaskRecord {
	return extension.TaskRecord{
		ID:           task.ID,
		Title:        task.Title,
		Description:  task.Description,
		Status:       task.Status,
		DueDate:      task.DueDate,
		CompletedAt:  task.CompletedAt,
		AssigneeID:   task.AssigneeID,
		AssigneeName: task.AssigneeName,
		RelatedType:  task.RelatedType,
		RelatedID:    task.RelatedID,
		RelatedName:  task.RelatedName,
		CreatedAt:    task.CreatedAt,
	}
}

func (h *Host) ListNotes(ctx context.Context, workspaceID string, filter extension.NoteFilter) ([]extension.NoteRecord, int, error) {
	notes, total, err := h.store.ListNotesPaginated(ctx, workspaceID, store.NoteFilter{
		CompanyID:     filter.CompanyID,
		PersonID:      filter.PersonID,
		OpportunityID: filter.OpportunityID,
		Search:        filter.Search,
		Limit:         filter.Limit,
		Offset:        filter.Offset,
	})
	if err != nil {
		return nil, 0, err
	}
	result := make([]extension.NoteRecord, 0, len(notes))
	for _, note := range notes {
		result = append(result, platformNoteToExtension(note))
	}
	return result, total, nil
}

func (h *Host) GetNote(ctx context.Context, workspaceID, id string) (extension.NoteRecord, error) {
	note, err := h.store.GetNoteByID(ctx, workspaceID, id)
	if err != nil {
		return extension.NoteRecord{}, err
	}
	return platformNoteToExtension(note), nil
}

func (h *Host) UpdateNote(ctx context.Context, workspaceID, actorID, id string, fields map[string]any) (extension.NoteRecord, error) {
	if fields == nil {
		return extension.NoteRecord{}, fmt.Errorf("%w: request body must be a JSON object", extension.ErrInvalidInput)
	}
	note, err := h.store.UpdateNote(ctx, workspaceID, actorID, id, fields)
	if err != nil {
		return extension.NoteRecord{}, err
	}
	return platformNoteToExtension(note), nil
}

func (h *Host) DeleteNote(ctx context.Context, workspaceID, actorID, id string) error {
	return h.store.DeleteNote(ctx, workspaceID, actorID, id)
}

func (h *Host) ListTasks(ctx context.Context, workspaceID string, filter extension.TaskFilter) ([]extension.TaskRecord, int, error) {
	tasks, total, err := h.store.ListTasksPaginated(ctx, workspaceID, store.TaskFilterExtended{
		Status:      filter.Status,
		RelatedType: filter.RelatedType,
		RelatedID:   filter.RelatedID,
		Search:      filter.Search,
		Limit:       filter.Limit,
		Offset:      filter.Offset,
	})
	if err != nil {
		return nil, 0, err
	}
	result := make([]extension.TaskRecord, 0, len(tasks))
	for _, task := range tasks {
		result = append(result, platformTaskToExtension(task))
	}
	return result, total, nil
}

func (h *Host) GetTask(ctx context.Context, workspaceID, id string) (extension.TaskRecord, error) {
	task, err := h.store.GetTaskByID(ctx, workspaceID, id)
	if err != nil {
		return extension.TaskRecord{}, err
	}
	return platformTaskToExtension(task), nil
}

func (h *Host) UpdateTask(ctx context.Context, workspaceID, actorID, id string, fields map[string]any) (extension.TaskRecord, error) {
	if fields == nil {
		return extension.TaskRecord{}, fmt.Errorf("%w: request body must be a JSON object", extension.ErrInvalidInput)
	}
	task, err := h.store.UpdateTask(ctx, workspaceID, actorID, id, fields)
	if err != nil {
		return extension.TaskRecord{}, err
	}
	return platformTaskToExtension(task), nil
}

func (h *Host) DeleteTask(ctx context.Context, workspaceID, actorID, id string) error {
	return h.store.DeleteTaskByID(ctx, workspaceID, actorID, id)
}
