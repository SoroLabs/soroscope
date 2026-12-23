import React, { useState, useRef, useEffect, useMemo } from 'react';
import { ContractFunction, SimulationInputs } from '../lib/sorobantypes';
import {
    Search,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    ChevronRight,
    Code2,
    X,
    Star,
    Bookmark,
    Trash2,
    Play,
} from 'lucide-react';
import {
    loadPresets,
    savePreset,
    deletePreset,
    reconcilePresetInputs,
    loadFavoriteFunctions,
    toggleFavoriteFunction,
    type FunctionPreset,
} from '../lib/functionPresets';

interface FunctionSidebarProps {
    functions: ContractFunction[];
    selectedFunction: ContractFunction;
    onSelect: (func: ContractFunction) => void;
    contractId?: string;
    currentInputs?: SimulationInputs;
    onApplyPreset?: (preset: FunctionPreset, reconciledInputs: SimulationInputs) => void;
}

export const FunctionSidebar: React.FC<FunctionSidebarProps> = ({
    functions,
    selectedFunction,
    onSelect,
    contractId,
    currentInputs = {},
    onApplyPreset,
}) => {
    const [isOpen, setIsOpen] = useState(true);
    const [searchQuery, setSearchQuery] = useState('');
    const [collapsed, setCollapsed] = useState(false);
    const [favoritesOnly, setFavoritesOnly] = useState(false);
    const [favorites, setFavorites] = useState<string[]>(() => loadFavoriteFunctions(contractId));
    const [presets, setPresets] = useState<FunctionPreset[]>(() =>
        loadPresets(contractId, selectedFunction.name)
    );
    const [presetName, setPresetName] = useState('');
    const [presetNotice, setPresetNotice] = useState<string | null>(null);
    const searchRef = useRef<HTMLInputElement>(null);

    useEffect(() => {
        setFavorites(loadFavoriteFunctions(contractId));
    }, [contractId]);

    useEffect(() => {
        setPresets(loadPresets(contractId, selectedFunction.name));
        setPresetNotice(null);
    }, [contractId, selectedFunction.name]);

    const handleToggleFavorite = (e: React.MouseEvent, funcName: string) => {
        e.stopPropagation();
        const next = toggleFavoriteFunction(contractId, funcName);
        setFavorites(next);
    };

    const handleSavePreset = () => {
        const trimmed = presetName.trim();
        if (!trimmed) return;
        const saved = savePreset(contractId, selectedFunction.name, trimmed, currentInputs);
        if (saved) {
            setPresets(loadPresets(contractId, selectedFunction.name));
            setPresetName('');
            setPresetNotice(`Saved preset "${saved.name}".`);
        }
    };

    const handleLoadPreset = (preset: FunctionPreset) => {
        const { values, missingFields, droppedFields } = reconcilePresetInputs(
            preset.inputs,
            selectedFunction.inputs
        );
        onApplyPreset?.(preset, values);
        if (missingFields.length > 0 || droppedFields.length > 0) {
            const parts: string[] = [];
            if (missingFields.length > 0) parts.push(`missing: ${missingFields.join(', ')}`);
            if (droppedFields.length > 0) parts.push(`ignored: ${droppedFields.join(', ')}`);
            setPresetNotice(`Loaded "${preset.name}" (${parts.join('; ')}).`);
        } else {
            setPresetNotice(`Loaded "${preset.name}".`);
        }
    };

    const handleDeletePreset = (presetId: string) => {
        const next = deletePreset(contractId, selectedFunction.name, presetId);
        setPresets(next);
        setPresetNotice(null);
    };

    const favoriteSet = useMemo(() => new Set(favorites), [favorites]);

    // Focus the search input when the sidebar opens
    useEffect(() => {
        if (isOpen && !collapsed && searchRef.current) {
            searchRef.current.focus();
        }
    }, [isOpen, collapsed]);

    const filteredFunctions = useMemo(() => {
        const query = searchQuery.toLowerCase().trim();
        const matches = functions.filter((func) => {
            if (favoritesOnly && !favoriteSet.has(func.name)) return false;
            if (!query) return true;
            const matchesName = func.name.toLowerCase().includes(query);
            const matchesInputs = func.inputs.some(
                (input) =>
                    input.name.toLowerCase().includes(query) ||
                    input.type.toLowerCase().includes(query) ||
                    (input.description && input.description.toLowerCase().includes(query))
            );
            const matchesOutput = func.outputs && func.outputs.toLowerCase().includes(query);
            return matchesName || matchesInputs || matchesOutput;
        });
        return [...matches].sort((a, b) => {
            const aFav = favoriteSet.has(a.name) ? 1 : 0;
            const bFav = favoriteSet.has(b.name) ? 1 : 0;
            return bFav - aFav;
        });
    }, [functions, searchQuery, favoritesOnly, favoriteSet]);

    const clearSearch = () => {
        setSearchQuery('');
        searchRef.current?.focus();
    };

    return (
        <div style={{ position: 'relative', marginBottom: '24px' }}>
            {/* Toggle collapse / expand sidebar button */}
            <button
                onClick={() => setIsOpen((prev) => !prev)}
                title={isOpen ? 'Hide functions sidebar' : 'Show functions sidebar'}
                style={{
                    position: 'absolute',
                    top: '16px',
                    right: '-14px',
                    zIndex: 10,
                    width: '28px',
                    height: '28px',
                    borderRadius: '50%',
                    backgroundColor: 'var(--bg-card)',
                    border: '1px solid #30363d',
                    cursor: 'pointer',
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    color: 'var(--text-secondary)',
                    flexShrink: 0,
                }}
            >
                {isOpen ? <ChevronLeft size={14} /> : <ChevronRight size={14} />}
            </button>

            {isOpen && (
                <div
                    style={{
                        backgroundColor: 'var(--bg-card)',
                        borderRadius: '8px',
                        padding: '20px',
                        border: '1px solid #30363d',
                        display: 'flex',
                        flexDirection: 'column',
                        boxSizing: 'border-box',
                    }}
                >
                    <div
                        style={{
                            display: 'flex',
                            alignItems: 'center',
                            justifyContent: 'space-between',
                            marginBottom: '12px',
                        }}
                    >
                        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                            <Code2 size={16} color="#58a6ff" />
                            <h2
                                style={{
                                    margin: 0,
                                    fontSize: '16px',
                                    fontWeight: '600',
                                    color: '#58a6ff',
                                }}
                            >
                                Exported Functions
                            </h2>
                            <span
                                style={{
                                    fontSize: '11px',
                                    backgroundColor: '#21262d',
                                    color: 'var(--text-secondary)',
                                    borderRadius: '10px',
                                    padding: '1px 6px',
                                    lineHeight: '16px',
                                }}
                            >
                                {searchQuery ? `${filteredFunctions.length}/${functions.length}` : functions.length}
                            </span>
                        </div>
                        <button
                            onClick={() => setCollapsed((prev) => !prev)}
                            style={{
                                background: 'none',
                                border: 'none',
                                color: 'var(--text-secondary)',
                                cursor: 'pointer',
                                display: 'flex',
                                alignItems: 'center',
                                padding: '2px',
                            }}
                            title={collapsed ? 'Expand list' : 'Collapse list'}
                        >
                            {collapsed ? <ChevronDown size={16} /> : <ChevronUp size={16} />}
                        </button>
                    </div>

                    {/* Search input — always visible when sidebar is open so users
                        can filter even before expanding the full list (fixes #1292). */}
                    <div style={{ position: 'relative', marginBottom: collapsed ? '0' : '14px' }}>
                        <Search
                            size={14}
                            color="#8b949e"
                            style={{
                                position: 'absolute',
                                left: '12px',
                                top: '50%',
                                transform: 'translateY(-50%)',
                                pointerEvents: 'none',
                            }}
                        />
                        <input
                            ref={searchRef}
                            type="search"
                            placeholder="Search functions, args or types…"
                            value={searchQuery}
                            onChange={(e) => {
                                setSearchQuery(e.target.value);
                                // Auto-expand list when user starts typing
                                if (e.target.value && collapsed) {
                                    setCollapsed(false);
                                }
                            }}
                            aria-label="Search exported functions"
                            style={{
                                width: '100%',
                                padding: '9px 36px 9px 34px',
                                borderRadius: '6px',
                                border: '1px solid #30363d',
                                backgroundColor: '#0d1117',
                                color: '#c9d1d9',
                                fontSize: '13px',
                                outline: 'none',
                                boxSizing: 'border-box',
                            }}
                        />
                        {searchQuery && (
                            <button
                                onClick={clearSearch}
                                aria-label="Clear search"
                                style={{
                                    position: 'absolute',
                                    right: '10px',
                                    top: '50%',
                                    transform: 'translateY(-50%)',
                                    background: 'none',
                                    border: 'none',
                                    cursor: 'pointer',
                                    color: '#8b949e',
                                    display: 'flex',
                                    alignItems: 'center',
                                    padding: '2px',
                                }}
                            >
                                <X size={13} />
                            </button>
                        )}
                    </div>

                    {!collapsed && (
                        <>
                            {/* Favorites filter pill */}
                            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '10px' }}>
                                <button
                                    type="button"
                                    onClick={() => setFavoritesOnly((prev) => !prev)}
                                    aria-pressed={favoritesOnly}
                                    style={{
                                        display: 'inline-flex',
                                        alignItems: 'center',
                                        gap: '5px',
                                        padding: '4px 8px',
                                        borderRadius: '6px',
                                        border: `1px solid ${favoritesOnly ? '#e3b341' : '#30363d'}`,
                                        backgroundColor: favoritesOnly ? 'rgba(227, 179, 65, 0.14)' : '#161b22',
                                        color: favoritesOnly ? '#e3b341' : '#8b949e',
                                        fontSize: '11px',
                                        cursor: 'pointer',
                                    }}
                                >
                                    <Star size={12} fill={favoritesOnly ? '#e3b341' : 'none'} />
                                    Favorites ({favorites.length})
                                </button>
                            </div>

                            {/* Function list */}
                            <div
                                role="listbox"
                                aria-label="Contract functions"
                                style={{
                                    display: 'flex',
                                    flexDirection: 'column',
                                    gap: '8px',
                                    maxHeight: '320px',
                                    overflowY: 'auto',
                                }}
                            >
                                {filteredFunctions.length === 0 ? (
                                    <div
                                        style={{
                                            padding: '24px 16px',
                                            textAlign: 'center',
                                            color: 'var(--text-secondary)',
                                            fontSize: '13px',
                                        }}
                                    >
                                        No functions match &ldquo;{searchQuery}&rdquo;
                                    </div>
                                ) : (
                                    filteredFunctions.map((func) => {
                                        const isSelected = selectedFunction.name === func.name;
                                        return (
                                            <button
                                                key={func.name}
                                                role="option"
                                                aria-selected={isSelected}
                                                onClick={() => onSelect(func)}
                                                style={{
                                                    padding: '10px 14px',
                                                    backgroundColor: isSelected ? '#8957e5' : '#21262d',
                                                    color: isSelected ? '#fff' : '#c9d1d9',
                                                    border: isSelected ? '1px solid #8957e5' : '1px solid #30363d',
                                                    borderRadius: '6px',
                                                    textAlign: 'left',
                                                    cursor: 'pointer',
                                                    fontWeight: isSelected ? '600' : '500',
                                                    transition: 'all 0.2s',
                                                    fontSize: '13px',
                                                    display: 'flex',
                                                    justifyContent: 'space-between',
                                                    alignItems: 'center',
                                                }}
                                                onMouseEnter={(e) => {
                                                    if (!isSelected) {
                                                        e.currentTarget.style.backgroundColor = '#1c2128';
                                                        e.currentTarget.style.borderColor = '#8957e5';
                                                    }
                                                }}
                                                onMouseLeave={(e) => {
                                                    if (!isSelected) {
                                                        e.currentTarget.style.backgroundColor = '#21262d';
                                                        e.currentTarget.style.borderColor = '#30363d';
                                                    }
                                                }}
                                            >
                                                <span
                                                    style={{
                                                        display: 'inline-flex',
                                                        alignItems: 'center',
                                                        gap: '6px',
                                                        overflow: 'hidden',
                                                        marginRight: '8px',
                                                    }}
                                                >
                                                    <span
                                                        role="button"
                                                        tabIndex={0}
                                                        aria-label={
                                                            favoriteSet.has(func.name)
                                                                ? `Remove ${func.name} from favorites`
                                                                : `Add ${func.name} to favorites`
                                                        }
                                                        onClick={(e) => handleToggleFavorite(e, func.name)}
                                                        onKeyDown={(e) => {
                                                            if (e.key === 'Enter' || e.key === ' ') {
                                                                e.preventDefault();
                                                                handleToggleFavorite(e as unknown as React.MouseEvent, func.name);
                                                            }
                                                        }}
                                                        style={{
                                                            display: 'inline-flex',
                                                            alignItems: 'center',
                                                            color: favoriteSet.has(func.name) ? '#e3b341' : '#8b949e',
                                                            cursor: 'pointer',
                                                            flexShrink: 0,
                                                        }}
                                                    >
                                                        <Star
                                                            size={13}
                                                            fill={favoriteSet.has(func.name) ? '#e3b341' : 'none'}
                                                        />
                                                    </span>
                                                    <span
                                                        style={{
                                                            overflow: 'hidden',
                                                            textOverflow: 'ellipsis',
                                                            whiteSpace: 'nowrap',
                                                        }}
                                                    >
                                                        {func.name}
                                                    </span>
                                                </span>
                                                <span
                                                    style={{
                                                        fontSize: '11px',
                                                        opacity: '0.8',
                                                        flexShrink: 0,
                                                        fontFamily: 'monospace',
                                                    }}
                                                >
                                                    {func.inputs.length} arg{func.inputs.length === 1 ? '' : 's'}
                                                </span>
                                            </button>
                                        );
                                    })
                                )}
                            </div>

                            {/* Parameter Presets for selected function */}
                            <div
                                style={{
                                    marginTop: '14px',
                                    paddingTop: '14px',
                                    borderTop: '1px solid #30363d',
                                }}
                            >
                                <div
                                    style={{
                                        display: 'flex',
                                        alignItems: 'center',
                                        gap: '6px',
                                        marginBottom: '8px',
                                        fontSize: '12px',
                                        fontWeight: '600',
                                        color: '#c9d1d9',
                                    }}
                                >
                                    <Bookmark size={13} color="#58a6ff" />
                                    <span>Presets for {selectedFunction.name}</span>
                                </div>

                                <div style={{ display: 'flex', gap: '6px', marginBottom: '8px' }}>
                                    <input
                                        type="text"
                                        value={presetName}
                                        onChange={(e) => setPresetName(e.target.value)}
                                        onKeyDown={(e) => {
                                            if (e.key === 'Enter') {
                                                e.preventDefault();
                                                handleSavePreset();
                                            }
                                        }}
                                        placeholder="Preset name..."
                                        aria-label="New preset name"
                                        style={{
                                            flex: 1,
                                            minWidth: 0,
                                            padding: '6px 8px',
                                            borderRadius: '6px',
                                            border: '1px solid #30363d',
                                            backgroundColor: '#0d1117',
                                            color: '#c9d1d9',
                                            fontSize: '12px',
                                        }}
                                    />
                                    <button
                                        type="button"
                                        onClick={handleSavePreset}
                                        disabled={!presetName.trim()}
                                        style={{
                                            padding: '6px 10px',
                                            borderRadius: '6px',
                                            border: '1px solid #30363d',
                                            backgroundColor: presetName.trim() ? '#238636' : '#21262d',
                                            color: '#ffffff',
                                            fontSize: '12px',
                                            cursor: presetName.trim() ? 'pointer' : 'not-allowed',
                                            opacity: presetName.trim() ? 1 : 0.5,
                                        }}
                                    >
                                        Save
                                    </button>
                                </div>

                                {presetNotice && (
                                    <p style={{ margin: '0 0 8px 0', fontSize: '11px', color: '#58a6ff' }}>
                                        {presetNotice}
                                    </p>
                                )}

                                {presets.length === 0 ? (
                                    <p style={{ margin: 0, fontSize: '11px', color: 'var(--text-secondary)' }}>
                                        No saved presets for this function.
                                    </p>
                                ) : (
                                    <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
                                        {presets.map((preset) => (
                                            <div
                                                key={preset.id}
                                                style={{
                                                    display: 'flex',
                                                    alignItems: 'center',
                                                    justifyContent: 'space-between',
                                                    gap: '6px',
                                                    padding: '6px 8px',
                                                    borderRadius: '6px',
                                                    border: '1px solid #30363d',
                                                    backgroundColor: '#161b22',
                                                    fontSize: '12px',
                                                    color: '#c9d1d9',
                                                }}
                                            >
                                                <span
                                                    style={{
                                                        overflow: 'hidden',
                                                        textOverflow: 'ellipsis',
                                                        whiteSpace: 'nowrap',
                                                    }}
                                                    title={preset.name}
                                                >
                                                    {preset.name}
                                                </span>
                                                <div style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', flexShrink: 0 }}>
                                                    <button
                                                        type="button"
                                                        onClick={() => handleLoadPreset(preset)}
                                                        aria-label={`Load preset ${preset.name}`}
                                                        title="Load preset into form"
                                                        style={{
                                                            display: 'inline-flex',
                                                            alignItems: 'center',
                                                            gap: '3px',
                                                            padding: '3px 6px',
                                                            borderRadius: '4px',
                                                            border: '1px solid #30363d',
                                                            backgroundColor: '#0d1117',
                                                            color: '#00d9ff',
                                                            fontSize: '11px',
                                                            cursor: 'pointer',
                                                        }}
                                                    >
                                                        <Play size={10} /> Load
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={() => handleDeletePreset(preset.id)}
                                                        aria-label={`Delete preset ${preset.name}`}
                                                        title="Delete preset"
                                                        style={{
                                                            display: 'inline-flex',
                                                            alignItems: 'center',
                                                            padding: '4px',
                                                            borderRadius: '4px',
                                                            border: '1px solid #30363d',
                                                            backgroundColor: '#0d1117',
                                                            color: '#f85149',
                                                            cursor: 'pointer',
                                                        }}
                                                    >
                                                        <Trash2 size={11} />
                                                    </button>
                                                </div>
                                            </div>
                                        ))}
                                    </div>
                                )}
                            </div>
                        </>
                    )}
                </div>
            )}
        </div>
    );
};
