import React, { useCallback, useEffect, useRef } from 'react';
import { ContractFunction, SimulationInputs } from '../lib/sorobantypes';
import { DynamicForm } from './DynamicForm';
import { CopyButton } from './CopyButton';
import {
    buildCurlCommand,
    buildSimulationRequest,
    formatRequestJson,
} from '../lib/requestExport';

interface ContractInteractionProps {
    selectedFunction: ContractFunction;
    loading: boolean;
    onSubmit: (inputs: SimulationInputs, signal?: AbortSignal) => Promise<void>;
    contractId?: string;
    baseUrl?: string;
    wasmBytes?: string | null;
}

export const ContractInteraction: React.FC<ContractInteractionProps> = ({
    selectedFunction,
    loading,
    onSubmit,
    contractId = '',
    baseUrl,
    wasmBytes = null,
}) => {
    const requestIdRef = useRef<number>(0);
    const abortControllerRef = useRef<AbortController | null>(null);
    const latestInputsRef = useRef<SimulationInputs>({});

    useEffect(() => {
        latestInputsRef.current = {};
    }, [selectedFunction.name]);

    const handleInputChange = useCallback((inputs: SimulationInputs) => {
        latestInputsRef.current = inputs;
    }, []);

    const buildRequest = useCallback(
        () =>
            buildSimulationRequest({
                baseUrl,
                contractId,
                functionName: selectedFunction.name,
                inputs: latestInputsRef.current,
                wasmBytes,
            }),
        [baseUrl, contractId, selectedFunction.name, wasmBytes]
    );

    const buildRequestJson = useCallback(
        () => formatRequestJson(buildRequest()),
        [buildRequest]
    );

    const buildRequestCurl = useCallback(
        () => buildCurlCommand(buildRequest()),
        [buildRequest]
    );

    useEffect(() => {
        return () => {
            if (abortControllerRef.current) {
                abortControllerRef.current.abort();
                abortControllerRef.current = null;
            }
        };
    }, []);

    const handleSubmit = useCallback(
        async (inputs: SimulationInputs): Promise<void> => {
            const requestId = ++requestIdRef.current;

            if (abortControllerRef.current) {
                abortControllerRef.current.abort();
            }

            const controller = new AbortController();
            abortControllerRef.current = controller;

            try {
                await onSubmit(inputs, controller.signal);
            } catch (err) {
                if (
                    controller.signal.aborted ||
                    (err instanceof Error && err.name === 'AbortError')
                ) {
                    return;
                }
                throw err;
            } finally {
                if (requestId !== requestIdRef.current) {
                    // A newer request has superseded this one; ignore results.
                    return;
                }
                if (abortControllerRef.current === controller) {
                    abortControllerRef.current = null;
                }
            }
        },
        [onSubmit]
    );

    return (
        <div
            style={{
                backgroundColor: 'var(--bg-card)',
                borderRadius: '8px',
                padding: '24px',
                border: '1px solid var(--border-default)',
            }}
        >
            <div
                style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: '12px',
                    margin: '0 0 16px 0',
                }}
            >
                <h2
                    style={{
                        margin: 0,
                        fontSize: '18px',
                        fontWeight: '600',
                        color: '#58a6ff',
                    }}
                >
                    {selectedFunction.name}
                </h2>
                <div style={{ display: 'flex', gap: '8px' }}>
                    <CopyButton
                        text=""
                        buildText={buildRequestJson}
                        label="Copy JSON"
                        ariaLabel="Copy simulation request as JSON"
                        variant="outline"
                    />
                    <CopyButton
                        text=""
                        buildText={buildRequestCurl}
                        label="Copy cURL"
                        ariaLabel="Copy simulation request as cURL"
                        variant="outline"
                    />
                </div>
            </div>
            <DynamicForm
                func={selectedFunction}
                onSubmit={handleSubmit}
                onInputChange={handleInputChange}
                loading={loading}
            />
        </div>
    );
};