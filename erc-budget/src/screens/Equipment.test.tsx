/**
 * Equipment "Duplicate": opens the Add form pre-filled from an existing item
 * (name suffixed " (copy)"), so the copy can be tweaked (e.g. another Work
 * Package) and saved as a new item — never as an update of the original.
 */

import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { Equipment } from './Equipment';
import { useProjectStore } from '../store/projectStore';
import * as commands from '../ipc/commands';
import type { BudgetSummaryDto, EquipmentItemDetailDto, ProjectConfigInput } from '../types';

vi.mock('../ipc/commands', () => ({
  addEquipmentItem: vi.fn(),
  updateEquipmentItem: vi.fn(),
  deleteEquipmentItem: vi.fn(),
  previewEquipmentDepreciation: vi.fn().mockResolvedValue(null),
}));

const config: ProjectConfigInput = {
  project_title: 'Test Project',
  pi_name: 'Prof. Test',
  call_reference: 'HORIZON-CL4-2026',
  duration_years: 3,
  work_package_count: 3,
  work_package_names: [null, null, null],
  work_package_start_months: [1, 1, 1],
  work_package_end_months: [36, 36, 36],
  default_inflation_rate_pct: '0',
  try_eur_rate: '50',
  indirect_cost_rate_pct: '25',
  rate_version_id: 'v_from_2025_05_13',
  call_opening_date: null,
  project_start_date: null,
  funding_model: 'LumpSum',
};

const laptop: EquipmentItemDetailDto = {
  id: 'eq-1',
  name: 'Laptop',
  purchase_cost_eur: '2000',
  useful_lifetime_months: 48,
  grant_usage_pct: '80',
  grant_usage_months: 36,
  work_package_id: 2,
  theoretical_eligible_eur: '1200',
  maximum_eligible_eur: '1600',
  is_capped: false,
  eligible_depreciation_eur: '1200',
};

describe('Equipment — Duplicate', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(commands.previewEquipmentDepreciation).mockResolvedValue(null as never);
    useProjectStore.setState({
      projectConfig: config,
      summary: { equipment_detail: [laptop] } as unknown as BudgetSummaryDto,
    });
  });

  it('opens the Add form pre-filled with the item (name gets " (copy)")', () => {
    render(<Equipment onNext={vi.fn()} onBack={vi.fn()} />);
    fireEvent.click(screen.getByText('Duplicate'));

    expect((screen.getByLabelText(/Item Name/) as HTMLInputElement).value).toBe('Laptop (copy)');
    expect((screen.getByLabelText(/Purchase Cost/) as HTMLInputElement).value).toBe('2000');
    expect(screen.getByText('Add Item')).toBeTruthy();   // add mode, not "Update Item"
    expect(screen.queryByText('Update Item')).toBeNull();
  });

  it('saves the copy as a new item, not an update of the original', async () => {
    vi.mocked(commands.addEquipmentItem).mockResolvedValue({} as never);
    render(<Equipment onNext={vi.fn()} onBack={vi.fn()} />);
    fireEvent.click(screen.getByText('Duplicate'));
    fireEvent.click(screen.getByText('Add Item'));

    await waitFor(() => expect(commands.addEquipmentItem).toHaveBeenCalledTimes(1));
    expect(commands.updateEquipmentItem).not.toHaveBeenCalled();
    expect(commands.addEquipmentItem).toHaveBeenCalledWith({
      name: 'Laptop (copy)',
      purchase_cost_eur: '2000',
      useful_lifetime_months: 48,
      grant_usage_pct: '80',
      grant_usage_months: 36,
      work_package_id: 2,
    });
  });
});
